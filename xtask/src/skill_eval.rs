//! `cargo xtask skill-eval [WORKSPACE]`: the offline half of the `decider-core` skill eval.
//!
//! The eval is a fixed prompt set (`.claude/skills/decider-core/eval/cases.md`) that a person runs
//! by hand against an agent, with and without the skill (`docs/agent-setup.md`, "Evaluating the
//! skill"). This command needs no model. It checks that the prompt set is well formed, then grades
//! a workspace against the parts of the skill a machine can read:
//!
//! - every spec invariant names evidence that exists, including `replay-matches`;
//! - every `#[kani::proof]` harness has a `kani::cover!`, so it can't pass vacuously;
//! - every error code the template ships still exists (codes are added, never renamed).
//!
//! The gate runs it on this repository, the reference answer, so a broken grader or prompt set
//! fails CI. After an agent attempt, run it on the attempt's worktree together with `cargo xtask ci`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tidy::collect_files;
use crate::{say, spec_evidence};

/// The prompt set, relative to the repository root.
const CASES: &str = ".claude/skills/decider-core/eval/cases.md";

/// The relations a PR may declare (`AGENTS.md`); every case names the one a correct answer uses.
const RELATIONS: &[&str] = &["equivalence", "same contract", "bug fix", "new behavior"];

/// The fields every case must fill, each on its own `Field: value` line.
const FIELDS: &[&str] = &["Relation", "Prompt", "Expected"];

/// The attribute that opens a Kani harness that must show it reaches its paths.
const PROOF_ATTRIBUTE: &str = "#[kani::proof]";

/// The prefix shared by every Kani harness attribute, which ends the previous harness's body.
const ANY_PROOF_ATTRIBUTE: &str = "#[kani::proof";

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
    let mut problems = case_problems(&cases);
    match spec_evidence::review(workspace) {
        Ok(found) => problems.extend(found.problems),
        Err(message) => problems.push(message),
    }
    problems.extend(harnesses_without_cover(workspace)?);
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

fn harnesses_without_cover(workspace: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for file in crate_sources(workspace)? {
        let text =
            fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
        for harness in uncovered_harnesses(&text) {
            problems.push(format!(
                "{}: Kani harness `{harness}` has no `kani::cover!`",
                file.strip_prefix(workspace).unwrap_or(&file).display()
            ));
        }
    }
    Ok(problems)
}

/// The names of the `#[kani::proof]` harnesses in `text` whose bodies never call `kani::cover!`.
fn uncovered_harnesses(text: &str) -> Vec<String> {
    text.split(PROOF_ATTRIBUTE)
        .skip(1)
        .filter_map(|after| {
            let body = after
                .find(ANY_PROOF_ATTRIBUTE)
                .map_or(after, |end| after.get(..end).unwrap_or(after));
            if body.contains("kani::cover!") {
                return None;
            }
            let name = body.split("fn ").nth(1).unwrap_or_default();
            let name_end = name.find('(').unwrap_or(name.len());
            Some(name.get(..name_end).unwrap_or(name).trim().to_owned())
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
        CASES, case_problems, check, code_on_line, error_codes, grade, harnesses_without_cover,
        parse_cases, uncovered_harnesses,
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
            problem.starts_with("read .claude/skills/decider-core/eval/cases.md"),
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
        let uncovered = harnesses_without_cover(&workspace);
        let codes = error_codes(&workspace);
        let graded = grade(&reference, &workspace);
        fs::remove_dir_all(&workspace).expect("remove scratch workspace");
        fs::remove_dir_all(&reference).expect("remove scratch reference");
        assert_eq!(
            uncovered,
            Ok(vec![
                "crates/demo/src/proofs.rs: Kani harness `vacuous` has no `kani::cover!`"
                    .to_owned()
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
    fn a_harness_without_cover_is_named() {
        let source = "#[kani::proof]\nfn covered() { kani::cover!(true, \"x\"); }\n\
                      #[kani::proof_for_contract(f)]\nfn contract() {}\n\
                      #[kani::proof]\n#[kani::unwind(3)]\nfn vacuous() { assert!(true); }\n";
        assert_eq!(uncovered_harnesses(source), vec!["vacuous".to_owned()]);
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
