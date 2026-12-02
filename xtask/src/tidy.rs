//! `cargo xtask tidy`: structural rules clippy doesn't cover.
//!
//! - A source file has at most [`MAX_PRODUCTION_LINES`] lines before its `#[cfg(test)]` module.
//! - Every lint exception gives a reason.
//! - Every to-do marker names an issue, like `TODO(#123)`.
//! - The guard lines that keep the core pure are still present (see [`REQUIRED_LINES`]).
//! - Every `const` and `static`, public or private, has a `///` doc line saying what it is and why
//!   (Microsoft M-DOCUMENTED-MAGIC; undocumented constants were the top agent violation in the
//!   Jotteo audit).
//! - Comments describe the end state, not the change history: a `//` comment may not open with
//!   words like "added" or "previously" (see [`HISTORY_OPENINGS`]); history goes in commits and ADRs.
//! - No commented-out code: a `//` comment may not read like a Rust statement (see
//!   [`is_commented_out_code`]). AI tools copy defective commented-out code into new code (FSE 2026,
//!   "Comment Traps"); deleted code lives in git history.

use std::fs;
use std::path::{Path, PathBuf};

use crate::say;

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
        collect_rust_files(&root.join(dir), &mut files)?;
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

fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        if path.is_dir() && path.file_name().is_some_and(|name| name != "target") {
            collect_rust_files(&path, files)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{check_file, is_commented_out_code, is_history_comment};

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
}
