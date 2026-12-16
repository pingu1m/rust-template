//! `cargo xtask spec-evidence`: every invariant in `specs/` must name evidence that exists.
//!
//! In each spec package, a table whose header has an `Evidence` column lists invariants or
//! requirements, a `Pinned by` column edge cases and a `Check` column non-functional rows; messages
//! call any of them a "row". Every row must name at least one piece of evidence in backticks: a test or Kani harness function
//! (which must exist as `fn name` under `crates/`), a Lean theorem (`theorem name` in a `.lean`
//! file under `verification/`, outside Lake's `.lake` folders) or a path (which must exist in the
//! repository). A spec that promises an invariant nothing checks fails the gate. Every spec must
//! also contain a `replay-matches` invariant, because every domain in this template is
//! event-sourced. Files whose name starts with `_`, like `specs/_template.md`, are templates, not
//! specs, and are skipped.
//!
//! A cited function must be declared exactly once under `crates/` (a theorem no function shares a
//! name with, exactly once under `verification/`), and no two specs may cite the same name, so a
//! new spec can't pass on another domain's tests and a duplicate name can't hide which test is
//! meant.
//!
//! A spec whose header says `**Status:** draft` is a spec PR merged before its implementation: the
//! evidence it names that does not exist yet is reported as pending, not as a failure. Everything
//! else stays strict for a draft too (each row names evidence, `replay-matches` exists, names are
//! unambiguous). Any other status, or none, is checked strictly, so a spec can't be approved with
//! evidence that doesn't exist.
//!
//! A Kani harness parked with `#[cfg_attr(kani_slow, kani::proof)]` is not evidence: no job runs
//! it (docs/deeper-verification.md#slow-kani-harnesses), so a row that cites one fails, even with
//! other evidence beside it. The rule it was meant to prove needs a test, property or contract.
//!
//! A spec PR that changes an approved spec keeps it approved and starts each new row's Evidence
//! cell with `pending:`: only that row's missing evidence is pending, and every other row stays
//! strict. A cited `*.pending` file (a scenario no test runs yet) counts as missing, so only a
//! pending row may cite one. A pending row whose evidence all exists fails, so the implementation
//! PR drops the marker (docs/spec-governance.md#changing-an-approved-spec).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::say;
use crate::tidy::collect_files;

/// The invariant every spec package must contain: replaying the event log reproduces the state.
const REQUIRED_INVARIANT: &str = "replay-matches";

/// The file-name prefix that marks a template in `specs/`, which has placeholders, not evidence.
const TEMPLATE_PREFIX: char = '_';

/// Where the Lean theorems a spec may cite live: the formal model and the Aeneas proofs.
const LEAN_DIRECTORY: &str = "verification";

/// Build folders the declaration search skips: Cargo's, and Lake's, which also holds the sources
/// of the Lean dependencies, whose theorems are not the project's evidence.
const BUILD_FOLDERS: &[&str] = &["target", ".lake"];

/// The header field that says whether a spec is a draft or approved.
const STATUS_FIELD: &str = "**Status:**";

/// Headers of a column that cites evidence: requirements and invariants, edge cases, and
/// non-functional rows.
const EVIDENCE_COLUMNS: [&str; 3] = ["Evidence", "Pinned by", "Check"];

/// The status under which evidence that does not exist yet is pending, not missing.
const DRAFT: &str = "draft";

/// The attribute that parks a Kani harness: it compiles with every Kani run but is proved only on
/// request (`cargo xtask kani --slow`).
const PARKED_HARNESS: &str = "#[cfg_attr(kani_slow, kani::proof)]";

/// Opens the Evidence cell of a row whose evidence the spec's next version still waits for.
const PENDING_MARK: &str = "pending:";

/// Ends a contract file of the spec's next version, such as `desk.scenario.pending`.
const PENDING_SUFFIX: &str = ".pending";

/// How a spec treats evidence that does not exist yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strictness {
    /// `**Status:** draft`, or a `pending:` row: missing evidence is pending.
    Draft,
    /// Any other status, or none: missing evidence fails.
    Strict,
}

/// What the check found: failures, and the evidence drafts and pending rows still wait for.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Review {
    /// Problems that fail the gate.
    pub(crate) problems: Vec<String>,
    /// Evidence a draft spec or a pending row names that does not exist yet.
    pub(crate) pending: Vec<String>,
    /// How many invariant rows were read.
    pub(crate) invariants: usize,
}

/// Checks every `specs/*.md` except `README.md` and templates (names starting with `_`), and
/// prints each pending piece of evidence.
///
/// # Errors
///
/// Returns every invariant without evidence and every named piece of evidence that doesn't exist.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let found = review(root)?;
    for line in &found.pending {
        say(&format!("pending: {line}"));
    }
    if found.problems.is_empty() {
        say(&format!(
            "spec-evidence: ok ({} rows, {} pending)",
            found.invariants,
            found.pending.len()
        ));
        Ok(())
    } else {
        Err(found.problems.join("\n"))
    }
}

/// Reads every spec and sorts what it finds into problems and pending evidence.
///
/// # Errors
///
/// Returns an error when `specs/` or `crates/` can't be read.
pub(crate) fn review(root: &Path) -> Result<Review, String> {
    let declared = declarations(root)?;
    let parked = parked_harnesses(root)?;
    let mut found = Review::default();
    let mut citations: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for spec in spec_files(&root.join("specs"))? {
        let text =
            fs::read_to_string(&spec).map_err(|e| format!("read {}: {e}", spec.display()))?;
        let shown = spec
            .strip_prefix(root)
            .unwrap_or(&spec)
            .display()
            .to_string();
        let rows = evidence_rows(&text);
        // Every domain is event-sourced, so every spec must promise that replay reproduces state.
        if !rows.iter().any(|(id, _)| id == REQUIRED_INVARIANT) {
            found.problems.push(format!(
                "{shown}: missing the `{REQUIRED_INVARIANT}` row (every domain is event-sourced)"
            ));
        }
        let draft = is_draft(&text);
        for (id, evidence) in rows {
            found.invariants = found.invariants.saturating_add(1);
            let marked = evidence.starts_with(PENDING_MARK);
            let strictness = if draft || marked {
                Strictness::Draft
            } else {
                Strictness::Strict
            };
            let names = backticked(&evidence);
            if names.is_empty() {
                found
                    .problems
                    .push(format!("{shown}: row `{id}` names no evidence"));
            }
            let mut absent = false;
            for name in &names {
                cite(&mut citations, name, &shown);
                let cited = format!("{shown}: row `{id}` cites `{name}`");
                let count = occurrences(root, &declared, name);
                absent |= count == 0;
                found.judge(name, &cited, count, strictness);
            }
            found
                .problems
                .extend(parked_citations(&shown, &id, &names, &parked));
            if marked && !names.is_empty() && !absent {
                found.problems.push(format!(
                    "{shown}: row `{id}` is marked `{PENDING_MARK}` but all its evidence exists; drop the marker"
                ));
            }
        }
    }
    found.problems.extend(
        citations
            .into_iter()
            .filter(|(_, specs)| specs.len() > 1)
            .map(|(name, specs)| {
                let specs: Vec<String> = specs.into_iter().collect();
                format!(
                    "`{name}` is cited by {}; each spec needs its own evidence",
                    specs.join(", ")
                )
            }),
    );
    Ok(found)
}

/// How many times each function under `crates/` and each Lean theorem under `verification/` is
/// declared.
///
/// # Errors
///
/// Returns an error when a source folder can't be read.
fn declarations(root: &Path) -> Result<BTreeMap<String, usize>, String> {
    let functions = declaration_counts(&root.join("crates"), "rs", "fn ")?;
    let lean = root.join(LEAN_DIRECTORY);
    let theorems = if lean.is_dir() {
        declaration_counts(&lean, "lean", "theorem ")?
    } else {
        BTreeMap::new()
    };
    // A Kani harness and the Lean theorem it mirrors may share a name; the Rust function is meant.
    Ok(theorems.into_iter().chain(functions).collect())
}

impl Review {
    /// Records one cited piece of evidence by how often it exists: never, once, or ambiguously.
    fn judge(&mut self, name: &str, cited: &str, count: usize, strictness: Strictness) {
        let why = if name.ends_with(PENDING_SUFFIX) {
            "which waits for the next version"
        } else if strictness == Strictness::Draft {
            "which does not exist yet"
        } else {
            "which does not exist"
        };
        match count {
            0 if strictness == Strictness::Draft => self.pending.push(format!("{cited}, {why}")),
            0 => self.problems.push(format!("{cited}, {why}")),
            1 => {}
            _ => self.problems.push(format!(
                "{cited}, which is declared {count} times; cite a name declared once"
            )),
        }
    }
}

/// One problem per name in `names` that is a parked Kani harness: no job runs it.
fn parked_citations(
    shown: &str,
    id: &str,
    names: &[String],
    parked: &BTreeSet<String>,
) -> Vec<String> {
    names
        .iter()
        .filter(|name| parked.contains(*name))
        .map(|name| {
            format!(
                "{shown}: row `{id}` cites `{name}`, a Kani harness parked behind `kani_slow` that \
                 no job runs; cite the test, property or contract that carries the rule"
            )
        })
        .collect()
}

/// The names of the Kani harnesses under `crates/` parked with [`PARKED_HARNESS`].
///
/// # Errors
///
/// Returns an error when a source file can't be read.
fn parked_harnesses(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut files = Vec::new();
    collect_files(&root.join("crates"), "rs", &mut files)?;
    let mut parked = BTreeSet::new();
    for file in files {
        let text =
            fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
        parked.extend(parked_names(&text));
    }
    Ok(parked)
}

/// The name of the function after each [`PARKED_HARNESS`] attribute in a source file.
fn parked_names(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(PARKED_HARNESS)
        .skip(1)
        .filter_map(|after| declared_names(after, "fn ").next())
}

/// Records that `spec` cites the function `name`; paths may be shared, so they aren't recorded.
fn cite(citations: &mut BTreeMap<String, BTreeSet<String>>, name: &str, spec: &str) {
    if !name.contains('/') {
        citations
            .entry(name.to_owned())
            .or_default()
            .insert(spec.to_owned());
    }
}

/// How many times a cited piece of evidence exists: a path once or never (a `*.pending` file
/// always never), a function per `fn`.
fn occurrences(root: &Path, declared: &BTreeMap<String, usize>, name: &str) -> usize {
    if name.contains('/') {
        usize::from(root.join(name).exists() && !name.ends_with(PENDING_SUFFIX))
    } else {
        declared.get(name).copied().unwrap_or(0)
    }
}

/// Whether a spec's header says `**Status:** draft`.
pub(crate) fn is_draft(text: &str) -> bool {
    status(text) == Some(DRAFT)
}

/// The first word after the `**Status:**` field, if the spec has one.
fn status(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|line| line.split_once(STATUS_FIELD))
        .and_then(|(_, value)| value.split_whitespace().next())
}

/// The `(row id, evidence cell)` pairs from tables that have an evidence column.
fn evidence_rows(text: &str) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    let mut evidence_column: Option<usize> = None;
    for line in text.lines().map(str::trim) {
        if !line.starts_with('|') {
            evidence_column = None;
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' ')))
        {
            continue;
        }
        match evidence_column {
            None => {
                evidence_column = cells
                    .iter()
                    .position(|cell| EVIDENCE_COLUMNS.contains(cell));
            }
            Some(column) => {
                let id = cells
                    .first()
                    .map(|cell| cell.trim_matches('`').to_owned())
                    .unwrap_or_default();
                let evidence = cells.get(column).copied().unwrap_or_default().to_owned();
                rows.push((id, evidence));
            }
        }
    }
    rows
}

/// The text inside each pair of backticks.
fn backticked(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Every spec package in `dir`: Markdown files other than `README.md` and templates.
pub(crate) fn spec_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        let is_markdown = path.extension().is_some_and(|ext| ext == "md");
        let is_spec = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name != "README.md" && !name.starts_with(TEMPLATE_PREFIX));
        if is_markdown && is_spec {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The names following every `keyword` (such as `fn `) in a source file.
fn declared_names<'a>(text: &'a str, keyword: &'a str) -> impl Iterator<Item = String> + 'a {
    text.split(keyword)
        .skip(1)
        .map(|declaration| {
            declaration
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|name| !name.is_empty())
}

/// Adds the counts in `more` to `counts`.
fn add_counts(counts: &mut BTreeMap<String, usize>, more: BTreeMap<String, usize>) {
    for (name, count) in more {
        let total: &mut usize = counts.entry(name).or_default();
        *total = total.saturating_add(count);
    }
}

/// How many times each name after `keyword` is declared in the files with `extension` under
/// `dir`, outside build folders.
fn declaration_counts(
    dir: &Path,
    extension: &str,
    keyword: &str,
) -> Result<BTreeMap<String, usize>, String> {
    let mut names = BTreeMap::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        let is_build_folder = path
            .file_name()
            .is_some_and(|name| BUILD_FOLDERS.iter().any(|build| name == *build));
        if path.is_dir() && !is_build_folder {
            add_counts(&mut names, declaration_counts(&path, extension, keyword)?);
        } else if path.extension().is_some_and(|ext| ext == extension) {
            let text =
                fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
            for name in declared_names(&text, keyword) {
                let total: &mut usize = names.entry(name).or_default();
                *total = total.saturating_add(1);
            }
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{check, declared_names, evidence_rows, parked_names, review, status};

    /// The header of an invariant table, as in `specs/ledger.md`.
    const HEADER: &str = "| Id | Invariant | Evidence |\n|---|---|---|\n";

    /// A scratch repository with one source file and one spec; removed by the caller.
    fn scratch_repo(name: &str, spec_rows: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-spec-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("crates/demo")).expect("create crates");
        fs::create_dir_all(root.join("specs")).expect("create specs");
        fs::write(root.join("crates/demo/lib.rs"), "fn replay_is_exact() {}\n")
            .expect("write source");
        fs::write(root.join("specs/demo.md"), format!("{HEADER}{spec_rows}")).expect("write spec");
        root
    }

    fn run(name: &str, spec_rows: &str) -> Result<(), String> {
        let root = scratch_repo(name, spec_rows);
        let result = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        result
    }

    #[test]
    fn a_parked_harness_is_no_evidence() {
        let root = scratch_repo(
            "parked",
            "| `replay-matches` | x | `replay_is_exact` |\n| `law` | y | `replay_is_exact`, `big_law` |\n",
        );
        fs::write(
            root.join("crates/demo/proofs.rs"),
            "#[cfg_attr(kani_slow, kani::proof)]\n#[cfg_attr(kani_slow, kani::unwind(3))]\nfn big_law() {}\n",
        )
        .expect("write proofs");
        let result = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problems = result.expect_err("a parked harness is cited");
        assert!(
            problems.contains("row `law` cites `big_law`, a Kani harness parked"),
            "{problems}"
        );
        assert!(!problems.contains("`replay-matches`"), "{problems}");
    }

    #[test]
    fn parked_harness_names_skip_their_other_attributes() {
        let source = "#[kani::proof]\nfn fast() {}\n#[cfg_attr(kani_slow, kani::proof)]\n\
                      #[cfg_attr(kani_slow, kani::unwind(2))]\nfn slow_one() {}\n";
        assert_eq!(parked_names(source).collect::<Vec<_>>(), ["slow_one"]);
    }

    #[test]
    fn function_names_are_read_from_source() {
        let found: Vec<String> =
            declared_names("pub fn alpha() {}\nfn beta_2(x: u8) {}\nfn ", "fn ").collect();
        assert_eq!(found, ["alpha", "beta_2"]);
    }

    #[test]
    fn an_edge_case_pinned_by_cell_and_a_non_functional_check_cell_are_evidence_too() {
        let tables = "| Case | Expected | Pinned by |\n|---|---|---|\n| zero | rejected | `zero_is_rejected` |\n\n\
                      | Target | Number | Check |\n|---|---|---|\n| latency | 50 ms | `ops/slo.yaml` |\n\n\
                      | Term | Meaning |\n|---|---|\n| Checked | read twice |\n";
        assert_eq!(
            evidence_rows(tables),
            [
                ("zero".to_owned(), "`zero_is_rejected`".to_owned()),
                ("latency".to_owned(), "`ops/slo.yaml`".to_owned()),
            ]
        );
        let problems = run(
            "pinned",
            "| `replay-matches` | replay works | `replay_is_exact` |\n\n\
             | Case | Expected | Pinned by |\n|---|---|---|\n| zero | rejected | `no_such_test` |\n",
        )
        .expect_err("the edge case cites a missing test");
        assert!(
            problems.contains("row `zero` cites `no_such_test`"),
            "{problems}"
        );
    }

    #[test]
    fn evidence_that_exists_passes() {
        assert_eq!(
            run(
                "ok",
                "| `replay-matches` | replay works | `replay_is_exact` |\n"
            ),
            Ok(())
        );
    }

    #[test]
    fn missing_or_absent_evidence_fails() {
        let rows = "| `replay-matches` | replay works | `replay_is_exact` |\n\
                    | `cited-ghost` | x | `no_such_test` |\n\
                    | `no-evidence` | y | a person checks |\n";
        let problems = run("bad", rows).expect_err("two invariants lack evidence");
        assert!(
            problems.contains("row `cited-ghost` cites `no_such_test`"),
            "{problems}"
        );
        assert!(
            problems.contains("`no-evidence` names no evidence"),
            "{problems}"
        );
    }

    #[test]
    fn a_lean_theorem_counts_as_evidence_and_its_build_folder_does_not() {
        let rows = "| `replay-matches` | replay works | `replay_is_exact` |\n\
                    | `capped` | never above capacity | Lean `never_exceeds_capacity` |\n";
        let root = scratch_repo("lean", rows);
        let model = root.join("verification/lean-model/Model");
        fs::create_dir_all(&model).expect("create model");
        fs::create_dir_all(root.join("verification/lean-model/.lake/packages/dep"))
            .expect("create build folder");
        let missing = check(&root);
        fs::write(
            root.join("verification/lean-model/.lake/packages/dep/Dep.lean"),
            "theorem never_exceeds_capacity : True := trivial\n",
        )
        .expect("write dependency");
        let only_in_a_dependency = check(&root);
        fs::write(
            model.join("Theorems.lean"),
            "theorem never_exceeds_capacity (b : Bucket) : b.tokens ≤ b.capacity := by\n  simp\n",
        )
        .expect("write theorem");
        let present = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let missing = missing.expect_err("no theorem yet");
        assert!(
            missing.contains("row `capped` cites `never_exceeds_capacity`"),
            "{missing}"
        );
        assert!(
            only_in_a_dependency.is_err(),
            "a dependency's theorem is not the project's"
        );
        assert_eq!(present, Ok(()));
    }

    #[test]
    fn a_template_is_skipped() {
        let root = scratch_repo(
            "template",
            "| `replay-matches` | replay works | `replay_is_exact` |\n",
        );
        fs::write(
            root.join("specs/_template.md"),
            format!("{HEADER}| `R1` | placeholder | `test_name_here` |\n"),
        )
        .expect("write template");
        let result = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn a_spec_without_the_replay_invariant_fails() {
        let problems = run("noreplay", "| `other` | z | `replay_is_exact` |\n")
            .expect_err("replay is required");
        assert!(problems.contains("replay-matches"), "{problems}");
    }

    #[test]
    fn a_draft_spec_reports_missing_evidence_as_pending() {
        let spec = |state: &str| {
            format!(
                "- **Status:** {state}\n\n{HEADER}| `replay-matches` | r | `replay_is_exact` |\n\
                 | `planned` | p | `not_written_yet` and `contracts/demo/new.scenario` |\n"
            )
        };
        let root = scratch_repo("draft", "");
        fs::write(root.join("specs/demo.md"), spec("draft")).expect("write draft");
        let draft = review(&root);
        let draft_check = check(&root);
        fs::write(root.join("specs/demo.md"), spec("approved")).expect("write approved");
        let approved = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let draft = draft.expect("readable repo");
        assert_eq!(draft.problems, Vec::<String>::new());
        assert_eq!(
            draft.pending,
            [
                "specs/demo.md: row `planned` cites `not_written_yet`, which does not exist yet",
                "specs/demo.md: row `planned` cites `contracts/demo/new.scenario`, which does not exist yet",
            ]
        );
        assert_eq!(draft_check, Ok(()));
        let problems = approved.expect_err("an approved spec is strict");
        assert!(
            problems.contains("`not_written_yet`, which does not exist"),
            "{problems}"
        );
    }

    /// An approved spec whose rows follow its `replay-matches` row.
    fn approved(rows: &str) -> String {
        format!(
            "- **Status:** approved\n\n{HEADER}| `replay-matches` | r | `replay_is_exact` |\n{rows}"
        )
    }

    /// Reviews a scratch repository holding `spec` and `contracts/demo/new.scenario.pending`.
    fn review_spec(name: &str, spec: &str) -> super::Review {
        let root = scratch_repo(name, "");
        fs::write(root.join("specs/demo.md"), spec).expect("write spec");
        fs::create_dir_all(root.join("contracts/demo")).expect("create contracts");
        fs::write(root.join("contracts/demo/new.scenario.pending"), "").expect("write scenario");
        let found = review(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        found.expect("readable repo")
    }

    #[test]
    fn a_pending_row_of_an_approved_spec_waits_and_the_other_rows_stay_strict() {
        let found = review_spec(
            "pending-row",
            &approved(
                "| `desk` | d | pending: `later` and `contracts/demo/new.scenario.pending` |\n\
                 | `old` | o | `gone` |\n",
            ),
        );
        assert_eq!(
            found.pending,
            [
                "specs/demo.md: row `desk` cites `later`, which does not exist yet",
                "specs/demo.md: row `desk` cites `contracts/demo/new.scenario.pending`, which waits for the next version",
            ]
        );
        assert_eq!(
            found.problems,
            ["specs/demo.md: row `old` cites `gone`, which does not exist"]
        );
    }

    #[test]
    fn only_a_pending_row_may_cite_a_pending_scenario() {
        let found = review_spec(
            "pending-cite",
            &approved("| `desk` | d | `contracts/demo/new.scenario.pending` |\n"),
        );
        assert_eq!(
            found.problems,
            [
                "specs/demo.md: row `desk` cites `contracts/demo/new.scenario.pending`, which waits for the next version"
            ]
        );
    }

    #[test]
    fn a_pending_row_whose_evidence_all_exists_must_drop_the_marker() {
        let found = review_spec(
            "pending-done",
            &approved("| `desk` | d | pending: property `replay_is_exact` |\n"),
        );
        assert!(
            found.problems.contains(
                &"specs/demo.md: row `desk` is marked `pending:` but all its evidence exists; drop the marker"
                    .to_owned()
            ),
            "{:?}",
            found.problems
        );
    }

    #[test]
    fn a_draft_still_needs_named_evidence_and_the_replay_invariant() {
        let rows = "| `other` | z | a person checks |\n";
        let root = scratch_repo("draft-strict", "");
        fs::write(
            root.join("specs/demo.md"),
            format!("- **Status:** draft\n\n{HEADER}{rows}"),
        )
        .expect("write draft");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problems = problems.expect_err("a draft is strict about everything else");
        assert!(problems.contains("`replay-matches`"), "{problems}");
        assert!(problems.contains("`other` names no evidence"), "{problems}");
    }

    #[test]
    fn the_status_is_the_first_word_after_the_field() {
        assert_eq!(status("- **Status:** draft (spec PR)\n"), Some("draft"));
        assert_eq!(status("- **Status:** approved\n"), Some("approved"));
        assert_eq!(status("no header\n"), None);
    }

    #[test]
    fn a_name_declared_twice_or_cited_by_two_specs_fails() {
        let root = scratch_repo(
            "ambiguous",
            "| `replay-matches` | r | `replay_is_exact` |\n",
        );
        fs::write(
            root.join("crates/demo/other.rs"),
            "fn twice() {}\nfn twice() {}\n",
        )
        .expect("write source");
        fs::write(
            root.join("specs/second.md"),
            format!(
                "- **Status:** draft\n\n{HEADER}| `replay-matches` | r | `replay_is_exact` |\n\
                 | `dup` | d | `twice` |\n"
            ),
        )
        .expect("write second spec");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problems = problems.expect_err("ambiguous evidence fails, draft or not");
        assert!(
            problems.contains("`twice`, which is declared 2 times"),
            "{problems}"
        );
        assert!(
            problems.contains(
                "`replay_is_exact` is cited by specs/demo.md, specs/second.md; each spec needs its own evidence"
            ),
            "{problems}"
        );
    }

    #[test]
    fn this_repository_has_evidence_for_every_invariant() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Ok(()));
    }
}
