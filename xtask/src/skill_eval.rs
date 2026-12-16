//! `cargo xtask skill-eval [WORKSPACE]`: the offline half of the `decider-core` skill eval.
//!
//! The eval is a fixed prompt set (`.agents/skills/decider-core/eval/cases.md`) that a person runs
//! by hand against an agent, with and without the skill (`docs/agent-setup.md`, "Evaluating the
//! skill"). This command needs no model. It checks that every skill under `.agents/skills/` is
//! well formed ([`crate::agent_skills`]) and that the `decider-core` prompt set names a relation
//! per case, then grades a workspace against the parts of the skill a machine can read:
//!
//! - every spec invariant names evidence that exists, including `replay-matches`;
//! - every Kani harness, parked ones included, has a `kani::cover!`, so it can't pass vacuously,
//!   and a `kani::any`, because a harness over fixed values is a unit test that costs a solver run;
//! - every error code the template ships still exists (codes are added, never renamed).
//!
//! The gate runs it on this repository, the reference answer, so a broken grader or prompt set
//! fails CI. After an agent attempt, run it on the attempt's worktree together with `cargo xtask ci`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tidy::collect_files;
use crate::{agent_skills, say, spec_evidence};

/// The prompt set, relative to the repository root.
const CASES: &str = ".agents/skills/decider-core/eval/cases.md";

/// The relations a PR may declare (`AGENTS.md`); every case names the one a correct answer uses.
const RELATIONS: &[&str] = &["equivalence", "same contract", "bug fix", "new behavior"];

/// The fields every case must fill, each on its own `Field: value` line.
const FIELDS: &[&str] = &["Relation", "Prompt", "Expected"];

/// The attributes that open a Kani harness that must show it reaches its paths: a harness the
/// `kani` job proves, and one parked behind `--cfg kani_slow` (`docs/deeper-verification.md`).
const PROOF_ATTRIBUTES: &[&str] = &["#[kani::proof]", "#[cfg_attr(kani_slow, kani::proof)]"];

/// The prefixes that open any Kani harness, each ending the previous harness's body.
const ANY_PROOF_ATTRIBUTES: &[&str] = &["#[kani::proof", "#[cfg_attr(kani_slow, kani::proof"];

/// The file name that holds an error enum and its stable `code()` strings.
const ERROR_FILE: &str = "error.rs";

/// One prompt in the eval.
#[derive(Debug)]
struct Case {
    id: String,
    fields: Vec<(String, String)>,
}

/// Checks the prompt set and grades this repository, the reference answer.
///
/// # Errors
///
/// Returns every problem with the prompt set or the reference answer.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    grade(root, root)
}

/// Checks the prompt set in `root` and grades `workspace` against the reference in `root`.
///
/// # Errors
///
/// Returns every problem found, one per line.
pub(crate) fn grade(root: &Path, workspace: &Path) -> Result<(), String> {
    let text = fs::read_to_string(root.join(CASES)).map_err(|e| format!("read {CASES}: {e}"))?;
    let cases = parse_cases(&text);
    let mut problems = agent_skills::problems(root);
    problems.extend(case_problems(&cases));
    match spec_evidence::review(workspace) {
        Ok(found) => problems.extend(found.problems),
        Err(message) => problems.push(message),
    }
    problems.extend(weak_harnesses(workspace)?);
    let reference_codes = error_codes(root)?;
    let workspace_codes = error_codes(workspace)?;
    problems.extend(reference_codes.difference(&workspace_codes).map(|code| {
        format!("error code `{code}` was removed or renamed; add codes, never rename")
    }));
    if problems.is_empty() {
        say(&format!("skill-eval: ok ({} cases)", cases.len()));
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Each `## id` section of the prompt set, with its `Field: value` lines.
fn parse_cases(text: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        if let Some(id) = line.strip_prefix("## ") {
            cases.push(Case {
                id: id.trim().to_owned(),
                fields: Vec::new(),
            });
        } else if let (Some(case), Some((name, value))) = (cases.last_mut(), line.split_once(": "))
            && FIELDS.contains(&name)
        {
            case.fields.push((name.to_owned(), value.trim().to_owned()));
        }
    }
    cases
}

fn case_problems(cases: &[Case]) -> Vec<String> {
    let mut problems = Vec::new();
    if cases.is_empty() {
        problems.push(format!("{CASES}: no cases"));
    }
    let mut seen = BTreeSet::new();
    for case in cases {
        if !seen.insert(case.id.as_str()) {
            problems.push(format!("{CASES}: case `{}` appears twice", case.id));
        }
        for field in FIELDS {
            let value = case
                .fields
                .iter()
                .find(|(name, _)| name == field)
                .map(|(_, value)| value.as_str());
            if value.is_none_or(str::is_empty) {
                problems.push(format!(
                    "{CASES}: case `{}` has no `{field}:` line",
                    case.id
                ));
            }
        }
        let relation = case.fields.iter().find(|(name, _)| name == "Relation");
        if let Some((_, value)) = relation
            && !RELATIONS.contains(&value.as_str())
        {
            problems.push(format!(
                "{CASES}: case `{}` relation `{value}` is not one of {}",
                case.id,
                RELATIONS.join(", ")
            ));
        }
    }
    problems
}

/// Every source file under `crates/` in a workspace.
fn crate_sources(workspace: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    collect_files(&workspace.join("crates"), "rs", &mut files)?;
    Ok(files)
}

fn weak_harnesses(workspace: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for file in crate_sources(workspace)? {
        let text =
            fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
        let shown = file.strip_prefix(workspace).unwrap_or(&file).display();
        for (harness, body) in harnesses(&text) {
            if !body.contains("kani::cover!") {
                problems.push(format!(
                    "{shown}: Kani harness `{harness}` has no `kani::cover!`"
                ));
            }
            if !has_symbolic_input(body) {
                problems.push(format!(
                    "{shown}: Kani harness `{harness}` has no `kani::any`; a harness over fixed \
                     values is a unit test, so write it as one"
                ));
            }
        }
    }
    Ok(problems)
}

/// Whether a harness body draws a symbolic value: `kani::any`, or a helper named `any_…` that
/// does (`any_status()` in the example's proofs).
fn has_symbolic_input(body: &str) -> bool {
    body.contains("kani::any")
        || body.match_indices("any_").any(|(at, _)| {
            body.get(..at)
                .and_then(|before| before.chars().next_back())
                .is_none_or(|previous| !(previous.is_alphanumeric() || previous == '_'))
        })
}

/// Each harness in `text` opened by one of [`PROOF_ATTRIBUTES`], as its name and its body up to
/// the next harness attribute of any kind.
fn harnesses(text: &str) -> Vec<(String, &str)> {
    let starts = |attributes: &[&str]| -> Vec<(usize, usize)> {
        let mut found: Vec<(usize, usize)> = attributes
            .iter()
            .flat_map(|attribute| {
                text.match_indices(attribute)
                    .map(|(at, matched)| (at, at + matched.len()))
            })
            .collect();
        found.sort_unstable();
        found
    };
    let boundaries = starts(ANY_PROOF_ATTRIBUTES);
    starts(PROOF_ATTRIBUTES)
        .into_iter()
        .map(|(_, body_start)| {
            let end = boundaries
                .iter()
                .map(|(at, _)| *at)
                .find(|at| *at >= body_start)
                .unwrap_or(text.len());
            let body = text.get(body_start..end).unwrap_or_default();
            let name = body.split("fn ").nth(1).unwrap_or_default();
            let name_end = name.find('(').unwrap_or(name.len());
            (name.get(..name_end).unwrap_or(name).trim().to_owned(), body)
        })
        .collect()
}

/// The string on every `=> "code"` line of every `error.rs` under `crates/`.
fn error_codes(workspace: &Path) -> Result<BTreeSet<String>, String> {
    let mut codes = BTreeSet::new();
    for file in crate_sources(workspace)? {
        if file.file_name().is_some_and(|name| name == ERROR_FILE) {
            let text =
                fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
            codes.extend(text.lines().filter_map(code_on_line));
        }
    }
    Ok(codes)
}

/// The quoted code in a match arm like `Self::NotOpen => "not-open",`.
fn code_on_line(line: &str) -> Option<String> {
    let quoted = line.trim().split_once("=> \"")?.1;
    let code = quoted.strip_suffix("\",")?;
    let is_code = !code.is_empty()
        && code
            .chars()
            .all(|character| character.is_ascii_lowercase() || character == '-');
    is_code.then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{
        CASES, case_problems, check, code_on_line, error_codes, grade, harnesses,
        has_symbolic_input, parse_cases, weak_harnesses,
    };

    fn repo_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
    }

    /// A scratch workspace with one crate holding `proofs` and `error` sources; removed by the caller.
    fn scratch_workspace(name: &str, proofs: &str, error: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-skill-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("crates/demo/src")).expect("create crate");
        fs::create_dir_all(root.join("specs")).expect("create specs");
        fs::write(root.join("crates/demo/src/proofs.rs"), proofs).expect("write proofs");
        fs::write(root.join("crates/demo/src/error.rs"), error).expect("write error");
        fs::write(
            root.join("specs/demo.md"),
            "| Id | Invariant | Evidence |\n|---|---|---|\n| `conservation` | x | `no_such_test` |\n",
        )
        .expect("write spec");
        root
    }

    #[test]
    fn this_repository_passes_its_own_skill_eval() {
        assert_eq!(check(repo_root()), Ok(()));
    }

    #[test]
    fn a_repository_without_the_prompt_set_fails() {
        let root = scratch_workspace("no-cases", "", "");
        let checked = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch workspace");
        let problem = checked.expect_err("no prompt set");
        assert!(
            problem.starts_with("read .agents/skills/decider-core/eval/cases.md"),
            "{problem}"
        );
    }

    #[test]
    fn a_workspace_missing_covers_codes_and_specs_fails() {
        let workspace = scratch_workspace(
            "grade",
            "#[kani::proof]\nfn vacuous() {}\n",
            "Self::NotOpen => \"not-open\",\n",
        );
        let reference = scratch_workspace(
            "reference",
            "",
            "Self::NotOpen => \"not-open\",\nSelf::Gone => \"reference-only\",\n",
        );
        let cases = reference.join(CASES);
        fs::create_dir_all(cases.parent().expect("a parent")).expect("create eval folder");
        fs::copy(repo_root().join(CASES), &cases).expect("copy the prompt set");
        let uncovered = weak_harnesses(&workspace);
        let codes = error_codes(&workspace);
        let graded = grade(&reference, &workspace);
        fs::remove_dir_all(&workspace).expect("remove scratch workspace");
        fs::remove_dir_all(&reference).expect("remove scratch reference");
        assert_eq!(
            uncovered,
            Ok(vec![
                "crates/demo/src/proofs.rs: Kani harness `vacuous` has no `kani::cover!`"
                    .to_owned(),
                "crates/demo/src/proofs.rs: Kani harness `vacuous` has no `kani::any`; a harness \
                 over fixed values is a unit test, so write it as one"
                    .to_owned(),
            ])
        );
        assert_eq!(codes, Ok(["not-open".to_owned()].into_iter().collect()));
        let problems = graded.expect_err("the workspace fails");
        assert!(problems.contains("`replay-matches`"), "{problems}");
        assert!(problems.contains("`vacuous`"), "{problems}");
        assert!(
            problems.contains("`reference-only` was removed"),
            "{problems}"
        );
        assert!(!problems.contains("`not-open` was removed"), "{problems}");
    }

    #[test]
    fn a_case_needs_every_field_and_a_known_relation() {
        let good = "## a\nRelation: bug fix\nPrompt: fix it\nExpected: a failing test first\n";
        assert_eq!(case_problems(&parse_cases(good)), Vec::<String>::new());
        let missing = "## a\nRelation: bug fix\nPrompt: fix it\n";
        assert_eq!(case_problems(&parse_cases(missing)).len(), 1);
        let unknown = "## a\nRelation: tweak\nPrompt: fix it\nExpected: x\n";
        assert_eq!(case_problems(&parse_cases(unknown)).len(), 1);
        let twice = format!("{good}{good}");
        assert_eq!(case_problems(&parse_cases(&twice)).len(), 1);
        assert_eq!(case_problems(&parse_cases("no cases")).len(), 1);
    }

    #[test]
    fn harnesses_are_read_up_to_the_next_harness_parked_ones_included() {
        let source = "#[kani::proof]\nfn covered() { kani::cover!(kani::any(), \"x\"); }\n\
                      #[kani::proof_for_contract(f)]\nfn contract() { kani::cover!(); }\n\
                      #[kani::proof]\n#[kani::unwind(3)]\nfn vacuous() { assert!(true); }\n\
                      #[cfg_attr(kani_slow, kani::proof)]\nfn parked() { kani::any::<u8>(); }\n";
        let found: Vec<(String, bool, bool)> = harnesses(source)
            .into_iter()
            .map(|(name, body)| {
                let covered = body.contains("kani::cover!");
                (name, covered, body.contains("kani::any"))
            })
            .collect();
        assert_eq!(
            found,
            [
                ("covered".to_owned(), true, true),
                ("vacuous".to_owned(), false, false),
                ("parked".to_owned(), false, true),
            ]
        );
    }

    #[test]
    fn symbolic_input_is_kani_any_or_an_any_helper() {
        assert!(has_symbolic_input("let x: u8 = kani::any();"));
        assert!(has_symbolic_input("let s = any_status();"));
        assert!(has_symbolic_input("decide(any_status(), c)"));
        assert!(!has_symbolic_input("let many_items = 3; company_name();"));
        assert!(!has_symbolic_input("decide(Status::Open, 5)"));
    }

    #[test]
    fn error_codes_are_read_from_match_arms() {
        assert_eq!(
            code_on_line("            Self::NotOpen => \"not-open\","),
            Some("not-open".to_owned())
        );
        assert_eq!(code_on_line("    x => \"Not a code\","), None);
        assert_eq!(code_on_line("    let x = 1;"), None);
    }
}
