//! `cargo xtask tidy`: structural rules clippy doesn't cover.
//!
//! - A source file has at most [`MAX_PRODUCTION_LINES`] lines before its `#[cfg(test)]` module.
//! - Every lint exception gives a reason.
//! - Every to-do marker names an issue, like `TODO(#123)`.
//! - The guard lines that keep the core pure are still present (see [`REQUIRED_LINES`]).
//! - Every `const` and `static`, public or private, has a `///` doc line saying what it is and why
//!   (Microsoft M-DOCUMENTED-MAGIC).
//! - Comments describe the end state, not the change history: a `//` comment may not open with
//!   words like "added" or "previously" (see [`HISTORY_OPENINGS`]); history goes in commits and ADRs.
//! - No commented-out code: a `//` comment may not read like a Rust statement (see
//!   [`is_commented_out_code`]). AI tools copy defective commented-out code into new code (FSE 2026,
//!   "Comment Traps"); deleted code lives in git history.
//! - Every backticked repository path in `AGENTS.md`, `docs/` and `plans/` exists (see
//!   [`doc_paths`]), so a rename can't leave the docs pointing at nothing. In a project made with
//!   Copier, the docs may name the paths it left in the template (the template-only paths, and the
//!   formal-model paths when it answered false; [`template_copies::paths_left_in_the_template`]).
//!   A plan may name the files its own work creates or deletes in its `## Creates` and `## Deletes`
//!   sections (see [`planned_paths`]); those paths may be missing anywhere in that plan only.
//! - `AGENTS.md` stays at most [`AGENTS_MAX_LINES`] lines: rules an agent wouldn't infer, not a tour.
//! - No tracked or new text file holds a zero-width or bidirectional control character (see
//!   [`crate::hidden_chars`]).
//! - `.claude/settings.json` and `.vscode/tasks.json` run only what the template allows (see
//!   [`crate::agent_config`]), and every git hook is a thin trigger for the gate (see
//!   [`crate::git_hooks`]).
//! - The golden event corpus and the migrations are append-only (see [`crate::append_only`]).
//! - Each Copier template copy renders back to its file (see [`crate::template_copies`]).
//! - Every contract copied from another repository matches its lock (see
//!   [`crate::contract_locks`]).

use std::fs;
use std::path::{Path, PathBuf};

use crate::{
    agent_config, append_only, contract_locks, git_hooks, hidden_chars, say, template_copies,
};

/// The largest a file may grow before it must be split (house standard: split above ~800).
const MAX_PRODUCTION_LINES: usize = 800;

/// Openings that mark a comment as change history rather than an explanation of the code.
const HISTORY_OPENINGS: &[&str] = &[
    "added",
    "changed",
    "now ",
    "previously",
    "was ",
    "fixed",
    "updated",
    "removed",
    "replaced",
];

/// Lines that must stay in a file, because removing them would quietly switch off a guarantee.
/// This file is owner-reviewed (CODEOWNERS), so the list itself can't be weakened unseen.
const REQUIRED_LINES: &[(&str, &str, &str)] = &[
    (
        "crates/domain/src/lib.rs",
        "#![no_std]",
        "the core must stay no_std, so it can't do I/O or read clocks",
    ),
    (
        "crates/domain/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]",
        "the core must deny raw arithmetic and indexing",
    ),
];

/// Openings that mark a comment as a Rust statement rather than prose.
const CODE_OPENINGS: &[&str] = &[
    "let ", "fn ", "pub ", "use ", "impl ", "struct ", "enum ", "match ", "return ", "if let ",
    "assert", "println!", "dbg!",
];

/// Characters that mark a backticked token as a pattern or placeholder rather than one real path.
const PATTERN_CHARACTERS: &[char] = &['*', '<', '>', '{', '}', '$'];

/// Claude Code's docs advise instruction files under about 200 lines; detail belongs in `docs/`.
const AGENTS_MAX_LINES: usize = 200;

/// Folders of Markdown whose backticked paths must exist, besides `AGENTS.md`; `docs` includes
/// `docs/adr`. A folder a checkout lacks is skipped.
const DOC_DIRECTORIES: &[&str] = &["docs", PLANS];

/// Where plans live; only a plan may name paths its own work creates or deletes.
const PLANS: &str = "plans";

/// Where ADRs live. A decided ADR (any status but `proposed`) is a record of its time, so the
/// paths it names may later move or go; a proposed one is still being written and is checked.
const ADRS: &str = "docs/adr";

/// The start of an ADR's status line, as `docs/adr/0000-template.md` writes it.
const ADR_STATUS: &str = "- **Status:** ";

/// The sections of a plan that list the files its work creates or deletes.
const PLANNED_SECTIONS: [&str; 2] = ["## Creates", "## Deletes"];

/// Top-level directories that hold build output, which docs may name but a checkout lacks.
const GENERATED_DIRECTORIES: &[&str] = &["target"];

/// An outer lint-exception attribute; built from pieces so this file doesn't flag itself.
const ALLOW_ATTRIBUTE: &str = concat!("#[", "allow(");
/// An inner (crate- or module-level) lint-exception attribute, built the same way.
const INNER_ALLOW_ATTRIBUTE: &str = concat!("#![", "allow(");
/// The to-do marker that must carry an issue number, built the same way.
const TASK_MARKER: &str = concat!("TO", "DO");

/// Checks every `.rs` file under `crates/` and `xtask/`.
///
/// # Errors
///
/// Returns every violation found, one per line.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    for dir in ["crates", "xtask"] {
        collect_files(&root.join(dir), "rs", &mut files)?;
    }
    let mut problems = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
        let shown = file
            .strip_prefix(root)
            .unwrap_or(file)
            .display()
            .to_string();
        problems.extend(check_file(&shown, &text));
    }
    problems.extend(check_required_lines(root));
    problems.extend(check_agents_length(root));
    problems.extend(check_doc_paths(root)?);
    problems.extend(hidden_chars::check(root));
    problems.extend(agent_config::check(root));
    problems.extend(git_hooks::check(root));
    problems.extend(append_only::check(root));
    problems.extend(template_copies::check(root));
    problems.extend(contract_locks::check(root));
    if problems.is_empty() {
        say(&format!("tidy: ok ({} files)", files.len()));
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn check_required_lines(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (path, line, why) in REQUIRED_LINES {
        let text = fs::read_to_string(root.join(path)).unwrap_or_default();
        if !text.lines().any(|candidate| candidate.trim() == *line) {
            problems.push(format!("{path}: missing `{line}` ({why})"));
        }
    }
    problems
}

fn check_agents_length(root: &Path) -> Vec<String> {
    let lines = fs::read_to_string(root.join("AGENTS.md")).map_or(0, |text| text.lines().count());
    if lines > AGENTS_MAX_LINES {
        vec![format!(
            "AGENTS.md: {lines} lines (max {AGENTS_MAX_LINES}); move detail to docs/"
        )]
    } else {
        Vec::new()
    }
}

fn check_doc_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut docs = vec![root.join("AGENTS.md")];
    for dir in DOC_DIRECTORIES {
        if root.join(dir).is_dir() {
            collect_files(&root.join(dir), "md", &mut docs)?;
        }
    }
    let template_only = template_copies::paths_left_in_the_template(root);
    let mut problems = Vec::new();
    for doc in &docs {
        let text = fs::read_to_string(doc).map_err(|e| format!("read {}: {e}", doc.display()))?;
        let shown = doc.strip_prefix(root).unwrap_or(doc).display().to_string();
        if doc.parent() == Some(&root.join(ADRS)) && is_decided_adr(&text) {
            continue;
        }
        let planned = if doc.parent() == Some(&root.join(PLANS)) {
            planned_paths(&text)
        } else {
            Vec::new()
        };
        for path in doc_paths(&text) {
            let top = path
                .trim_start_matches("./")
                .split('/')
                .next()
                .unwrap_or("");
            let names_repository =
                !top.is_empty() && root.join(top).is_dir() && !GENERATED_DIRECTORIES.contains(&top);
            let path_in_template = template_only
                .iter()
                .any(|kept| path.trim_start_matches("./").starts_with(kept));
            if names_repository
                && !path_in_template
                && !planned.contains(&path)
                && !root.join(path.trim_end_matches('/')).exists()
            {
                problems.push(format!(
                    "{shown}: `{path}` does not exist; fix or drop the reference"
                ));
            }
        }
    }
    Ok(problems)
}

/// Whether an ADR's status line says anything but `proposed`.
fn is_decided_adr(text: &str) -> bool {
    text.lines()
        .find_map(|line| line.strip_prefix(ADR_STATUS))
        .is_some_and(|status| !status.starts_with("proposed"))
}

/// Backticked tokens outside code blocks that look like one path: a `/`, no spaces, no pattern.
fn doc_paths(text: &str) -> Vec<&str> {
    let mut in_code_block = false;
    let mut paths = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }
        paths.extend(line.split('`').skip(1).step_by(2).filter(|token| {
            token.contains('/')
                && !token.contains(char::is_whitespace)
                && !token.contains(PATTERN_CHARACTERS)
        }));
    }
    paths
}

/// The backticked paths in a plan's [`PLANNED_SECTIONS`].
fn planned_paths(plan: &str) -> Vec<&str> {
    let mut in_planned_section = false;
    let mut paths = Vec::new();
    for line in plan.lines() {
        if line.starts_with("## ") {
            in_planned_section = PLANNED_SECTIONS.contains(&line.trim());
        }
        if in_planned_section {
            paths.extend(doc_paths(line));
        }
    }
    paths
}

fn check_file(shown: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let production = text
        .lines()
        .take_while(|line| line.trim() != "#[cfg(test)]")
        .count();
    if production > MAX_PRODUCTION_LINES {
        problems.push(format!(
            "{shown}: {production} lines before tests (max {MAX_PRODUCTION_LINES}); split it"
        ));
    }
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        if is_constant_item(line) && !has_doc_above(&lines, index) {
            problems.push(format!(
                "{shown}:{number}: constant without a `///` doc line saying what it is and why"
            ));
        }
        if is_history_comment(line) {
            problems.push(format!("{shown}:{number}: comment describes change history; say what the code does and why, and put history in the commit"));
        }
        if is_commented_out_code(line) {
            problems.push(format!(
                "{shown}:{number}: commented-out code; delete it (git keeps the history)"
            ));
        }
        let is_allow = line.contains(ALLOW_ATTRIBUTE) || line.contains(INNER_ALLOW_ATTRIBUTE);
        if is_allow && !line.contains("reason") {
            problems.push(format!("{shown}:{number}: lint exception without a reason; prefer #[expect(lint, reason = \"…\")]"));
        }
        if line.contains(TASK_MARKER) && !line.contains(&format!("{TASK_MARKER}(#")) {
            problems.push(format!(
                "{shown}:{number}: to-do marker without an issue number, write {TASK_MARKER}(#123)"
            ));
        }
    }
    problems
}

/// A `const` or `static` item declaration (not a `const fn`).
fn is_constant_item(line: &str) -> bool {
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub") {
        rest = after.trim_start();
        if rest.starts_with('(') {
            rest = rest
                .split_once(')')
                .map_or("", |(_, after)| after)
                .trim_start();
        }
    }
    let Some(item) = rest
        .strip_prefix("const ")
        .or_else(|| rest.strip_prefix("static "))
    else {
        return false;
    };
    !item.starts_with("fn ") && item.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
}

/// Whether the nearest line above, skipping attributes, is a `///` doc comment.
fn has_doc_above(lines: &[&str], index: usize) -> bool {
    lines[..index]
        .iter()
        .rev()
        .map(|line| line.trim_start())
        .find(|line| !line.starts_with("#["))
        .is_some_and(|line| line.starts_with("///"))
}

/// A plain `//` comment that opens like a change log ("// added …", "// previously …").
fn is_history_comment(line: &str) -> bool {
    let Some(comment) = plain_comment(line) else {
        return false;
    };
    let comment = comment.trim_start().to_lowercase();
    HISTORY_OPENINGS
        .iter()
        .any(|opening| comment.starts_with(opening))
}

/// A plain `//` comment that reads like code: it opens like a statement or ends like one.
fn is_commented_out_code(line: &str) -> bool {
    let Some(comment) = plain_comment(line) else {
        return false;
    };
    let comment = comment.trim();
    let ends_like_code = [";", "{", "}"].iter().any(|end| comment.ends_with(end));
    ends_like_code
        || CODE_OPENINGS
            .iter()
            .any(|opening| comment.starts_with(opening))
}

/// The text of a plain `//` comment line, excluding `///` and `//!` docs, which hold doctests.
fn plain_comment(line: &str) -> Option<&str> {
    let comment = line.trim_start().strip_prefix("//")?;
    (!comment.starts_with('/') && !comment.starts_with('!')).then_some(comment)
}

pub(crate) fn collect_files(
    dir: &Path,
    extension: &str,
    files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        if path.is_dir() && path.file_name().is_some_and(|name| name != "target") {
            collect_files(&path, extension, files)?;
        } else if path.extension().is_some_and(|ext| ext == extension) {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{
        AGENTS_MAX_LINES, ALLOW_ATTRIBUTE, INNER_ALLOW_ATTRIBUTE, MAX_PRODUCTION_LINES,
        TASK_MARKER, check, check_agents_length, check_doc_paths, check_file, check_required_lines,
        doc_paths, is_commented_out_code, is_constant_item, is_history_comment, planned_paths,
    };

    #[test]
    fn commented_out_statements_are_code() {
        for line in [
            "    // let total = balance + 1;",
            "// fn helper() {",
            "// }",
            "// println!(\"debug\")",
            "//    return Ok(account)",
        ] {
            assert!(is_commented_out_code(line), "{line}");
        }
    }

    #[test]
    fn prose_and_docs_are_not_code() {
        for line in [
            "// Write input from another thread, or both pipe buffers fill.",
            "/// let doctest = 1;",
            "//! use crate::Thing;",
            "let x = 1; // trailing note",
            "// A comment that wraps after a parenthetical (like this one),",
        ] {
            assert!(!is_commented_out_code(line), "{line}");
        }
    }

    #[test]
    fn history_openings_are_flagged_only_in_plain_comments() {
        assert!(is_history_comment("    // Previously this used a map."));
        assert!(!is_history_comment("/// Previously applied commands."));
        assert!(!is_history_comment("// The store keeps events in order."));
    }

    #[test]
    fn a_file_with_commented_out_code_fails() {
        let problems = check_file("demo.rs", "fn main() {}\n// let x = 1;\n");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("demo.rs:2: commented-out code"));
    }

    #[test]
    fn doc_paths_skip_code_blocks_commands_and_patterns() {
        let text = "See `crates/app/src/lib.rs` and `docs/`.\n\
                    Run `cargo xtask tidy` on `crates/*/Cargo.toml` or `<crate>/src`.\n\
                    ```bash\ncat `crates/ghost.rs`\n```\n";
        assert_eq!(doc_paths(text), ["crates/app/src/lib.rs", "docs/"]);
    }

    #[test]
    fn a_doc_naming_a_missing_path_fails() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-docs-{}", std::process::id()));
        fs::create_dir_all(root.join("docs")).expect("create docs");
        fs::create_dir_all(root.join("crates/real")).expect("create crate");
        fs::write(
            root.join("AGENTS.md"),
            "`crates/real/` `crates/gone.rs` `target/out.json` `elsewhere/x` `/init`\n",
        )
        .expect("write AGENTS.md");
        let problems = check_doc_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problems = problems.expect("readable docs");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("`crates/gone.rs` does not exist"));
    }

    #[test]
    fn only_a_proposed_adr_must_name_paths_that_exist() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-adr-{}", std::process::id()));
        fs::create_dir_all(root.join("docs/adr")).expect("create adr folder");
        fs::write(root.join("AGENTS.md"), "No paths.\n").expect("write AGENTS.md");
        for (file, status) in [
            ("0001-a.md", "accepted"),
            ("0002-b.md", "superseded by ADR 0003"),
            ("0003-c.md", "proposed"),
            ("0004-d.md", "proposed | accepted | rejected"),
        ] {
            fs::write(
                root.join("docs/adr").join(file),
                format!("# ADR\n\n- **Status:** {status}\n\nSee `docs/gone.md`.\n"),
            )
            .expect("write adr");
        }
        fs::write(
            root.join("docs/live.md"),
            "- **Status:** accepted\n`docs/gone.md`\n",
        )
        .expect("write doc");
        let problems = check_doc_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let mut problems = problems.expect("readable docs");
        problems.sort();
        assert_eq!(
            problems,
            [
                "docs/adr/0003-c.md: `docs/gone.md` does not exist; fix or drop the reference",
                "docs/adr/0004-d.md: `docs/gone.md` does not exist; fix or drop the reference",
                "docs/live.md: `docs/gone.md` does not exist; fix or drop the reference",
            ]
        );
    }

    #[test]
    fn a_generated_project_may_name_the_paths_it_left_in_the_template() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-formal-{}", std::process::id()));
        fs::create_dir_all(root.join("verification")).expect("create verification");
        fs::create_dir_all(root.join("crates")).expect("create crates");
        fs::create_dir_all(root.join(".github")).expect("create .github");
        fs::write(
            root.join("AGENTS.md"),
            "`verification/lean-model/` `verification/spec-mutants.sh` `verification/gone.md` \
             `crates/domain/tests/it/lean_oracle.rs` `.github/workflows/generated-project.yml`\n",
        )
        .expect("write AGENTS.md");
        let without_answers = check_doc_paths(&root);
        fs::write(root.join(".copier-answers.yml"), "formal_model: true\n").expect("write");
        let with_model = check_doc_paths(&root);
        fs::write(root.join(".copier-answers.yml"), "formal_model: false\n").expect("write");
        let without_model = check_doc_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(without_answers.expect("readable docs").len(), 5);
        assert_eq!(with_model.expect("readable docs").len(), 4);
        let without_model = without_model.expect("readable docs");
        assert_eq!(without_model.len(), 1, "{without_model:?}");
        assert!(without_model[0].contains("`verification/gone.md`"));
    }

    #[test]
    fn a_plan_naming_a_missing_path_fails() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-plans-{}", std::process::id()));
        fs::create_dir_all(root.join("plans")).expect("create plans");
        fs::create_dir_all(root.join("crates/real")).expect("create crate");
        fs::write(root.join("AGENTS.md"), "No paths.\n").expect("write AGENTS.md");
        fs::write(
            root.join("plans/7-demo.md"),
            "Touch `crates/real/` and `crates/gone.rs`.\n",
        )
        .expect("write plan");
        let problems = check_doc_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problems = problems.expect("readable docs");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("plans/7-demo.md: `crates/gone.rs` does not exist"));
    }

    #[test]
    fn planned_paths_come_only_from_the_creates_and_deletes_sections() {
        let text = "## Creates\n\n- `crates/a.rs`\n\n## Allowed files\n\n- `crates/b.rs`\n\n\
                    ## Deletes\n\n- `crates/c.rs`\n- `docs/d.md`\n\n## Steps\n\n- `crates/e.rs`\n";
        assert_eq!(
            planned_paths(text),
            ["crates/a.rs", "crates/c.rs", "docs/d.md"]
        );
    }

    #[test]
    fn a_plan_may_name_the_files_it_creates_or_deletes_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-planned-{}", std::process::id()));
        for dir in ["plans", "crates", "docs"] {
            fs::create_dir_all(root.join(dir)).expect("create dir");
        }
        fs::write(root.join("AGENTS.md"), "No paths.\n").expect("write AGENTS.md");
        fs::write(
            root.join("plans/7-x.md"),
            "## Creates\n\n- `crates/new.rs`\n\n## Deletes\n\n- `crates/old.rs`\n\n\
             ## Steps\n\nWrite `crates/new.rs`, delete `crates/old.rs`, edit `crates/other.rs`.\n",
        )
        .expect("write plan");
        fs::write(root.join("plans/8-y.md"), "Reuse `crates/new.rs`.\n").expect("write plan");
        fs::write(root.join("docs/a.md"), "## Creates\n\n- `crates/new.rs`\n").expect("write doc");
        let problems = check_doc_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let mut problems = problems.expect("readable docs");
        problems.sort();
        assert_eq!(
            problems,
            [
                "docs/a.md: `crates/new.rs` does not exist; fix or drop the reference",
                "plans/7-x.md: `crates/other.rs` does not exist; fix or drop the reference",
                "plans/8-y.md: `crates/new.rs` does not exist; fix or drop the reference",
            ]
        );
    }

    #[test]
    fn a_long_agents_file_fails() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-agents-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create root");
        fs::write(root.join("AGENTS.md"), "rule\n".repeat(AGENTS_MAX_LINES)).expect("write");
        let at_limit = check_agents_length(&root);
        fs::write(
            root.join("AGENTS.md"),
            "rule\n".repeat(AGENTS_MAX_LINES + 1),
        )
        .expect("write");
        let over = check_agents_length(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert!(at_limit.is_empty(), "{at_limit:?}");
        assert_eq!(over.len(), 1, "{over:?}");
        assert!(over[0].starts_with("AGENTS.md: 201 lines"), "{over:?}");
    }

    #[test]
    fn this_repository_is_tidy() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Ok(()));
    }

    #[test]
    fn a_nested_violation_fails_and_target_is_skipped() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-tree-{}", std::process::id()));
        for dir in ["crates/demo/src", "crates/demo/target", "xtask", "docs"] {
            fs::create_dir_all(root.join(dir)).expect("create dir");
        }
        let bad = "fn main() {}\n// let x = 1;\n";
        fs::write(root.join("crates/demo/src/lib.rs"), bad).expect("write source");
        fs::write(root.join("crates/demo/target/built.rs"), bad).expect("write build output");
        fs::write(root.join("crates/demo/notes.txt"), bad).expect("write text file");
        fs::write(root.join("AGENTS.md"), "No paths.\n").expect("write AGENTS.md");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problems = problems.expect_err("the nested file has commented-out code");
        assert!(
            problems.contains("lib.rs:2: commented-out code"),
            "{problems}"
        );
        assert!(!problems.contains("built.rs"), "{problems}");
        assert!(!problems.contains("notes.txt"), "{problems}");
    }

    #[test]
    fn a_file_longer_than_the_limit_before_its_tests_fails() {
        let at_limit = "fn f() {}\n".repeat(MAX_PRODUCTION_LINES);
        let over = "fn f() {}\n".repeat(MAX_PRODUCTION_LINES + 1);
        let long_tests = format!("fn f() {{}}\n#[cfg(test)]\n{over}");
        assert_eq!(check_file("demo.rs", &at_limit), Vec::<String>::new());
        assert_eq!(check_file("demo.rs", &long_tests), Vec::<String>::new());
        let problems = check_file("demo.rs", &format!("{over}#[cfg(test)]\n"));
        assert_eq!(
            problems,
            ["demo.rs: 801 lines before tests (max 800); split it"]
        );
    }

    #[test]
    fn a_lint_exception_needs_a_reason() {
        let outer = format!("{ALLOW_ATTRIBUTE}dead_code)]\nfn f() {{}}\n");
        let inner = format!("{INNER_ALLOW_ATTRIBUTE}dead_code)]\n");
        let explained = format!("{ALLOW_ATTRIBUTE}dead_code, reason = \"kept for the demo\")]\n");
        for text in [&outer, &inner] {
            let problems = check_file("demo.rs", text);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(
                problems[0].starts_with("demo.rs:1: lint exception without a reason"),
                "{problems:?}"
            );
        }
        assert_eq!(check_file("demo.rs", &explained), Vec::<String>::new());
    }

    #[test]
    fn a_to_do_marker_needs_an_issue_number() {
        let bare = format!("fn f() {{}} // {TASK_MARKER}: later\n");
        let numbered = format!("fn f() {{}} // {TASK_MARKER}(#12): later\n");
        let problems = check_file("demo.rs", &bare);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("demo.rs:1: to-do marker without an issue number"));
        assert_eq!(check_file("demo.rs", &numbered), Vec::<String>::new());
    }

    #[test]
    fn constant_items_are_recognised() {
        for line in [
            "const LIMIT: usize = 1;",
            "    pub const LIMIT: usize = 1;",
            "pub(crate) static NAMES: &[&str] = &[];",
            "const _: () = ();",
        ] {
            assert!(is_constant_item(line), "{line}");
        }
        for line in [
            "pub(crate) const fn helper() {}",
            "const fn helper() {}",
            "const lower: u8 = 1;",
            "let limit = LIMIT;",
            "pub fn constant() {}",
        ] {
            assert!(!is_constant_item(line), "{line}");
        }
    }

    #[test]
    fn a_constant_needs_a_doc_line_above_its_attributes() {
        let documented =
            "/// The limit.\n#[expect(dead_code, reason = \"demo\")]\nconst LIMIT: u8 = 1;\n";
        assert_eq!(check_file("demo.rs", documented), Vec::<String>::new());
        for text in [
            "const LIMIT: u8 = 1;\n",
            "fn f() {}\n#[expect(dead_code, reason = \"demo\")]\nconst LIMIT: u8 = 1;\n",
        ] {
            let problems = check_file("demo.rs", text);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(
                problems[0].contains(": constant without a `///` doc line"),
                "{problems:?}"
            );
        }
    }

    #[test]
    fn a_missing_required_line_fails() {
        let root = std::env::temp_dir().join(format!("xtask-tidy-required-{}", std::process::id()));
        fs::create_dir_all(root.join("crates/domain/src")).expect("create crate");
        let lib = root.join("crates/domain/src/lib.rs");
        fs::write(
            &lib,
            "//! Core.\n  #![no_std]\n#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]\n",
        )
        .expect("write lib.rs");
        let complete = check_required_lines(&root);
        fs::write(&lib, "//! Core.\n#![no_std]\n").expect("write lib.rs");
        let incomplete = check_required_lines(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(complete, Vec::<String>::new());
        assert_eq!(incomplete.len(), 1, "{incomplete:?}");
        assert!(
            incomplete[0].starts_with("crates/domain/src/lib.rs: missing `#![deny("),
            "{incomplete:?}"
        );
    }
}
