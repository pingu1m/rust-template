//! `cargo xtask tidy`: structural rules clippy doesn't cover.
//!
//! - A source file has at most [`MAX_PRODUCTION_LINES`] lines before its `#[cfg(test)]` module.
//! - Every lint exception gives a reason.
//! - Every to-do marker names an issue, like `TODO(#123)`.
//! - The guard lines that keep the core pure are still present (see [`REQUIRED_LINES`]).

use std::fs;
use std::path::{Path, PathBuf};

use crate::say;

/// The largest a file may grow before it must be split (house standard: split above ~800).
const MAX_PRODUCTION_LINES: usize = 800;

/// Lines that must stay in a file, because removing them would quietly switch off a guarantee.
/// This file is owner-reviewed (CODEOWNERS), so the list itself can't be weakened unseen.
const REQUIRED_LINES: &[(&str, &str, &str)] = &[
    (
        "crates/domain/src/lib.rs",
        "#![cfg_attr(not(kani), no_std)]",
        "the core must stay no_std, so it can't do I/O or read clocks",
    ),
    (
        "crates/domain/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]",
        "the core must deny raw arithmetic and indexing",
    ),
];

// Built from pieces so this file doesn't flag itself.
const ALLOW_ATTRIBUTE: &str = concat!("#[", "allow(");
const INNER_ALLOW_ATTRIBUTE: &str = concat!("#![", "allow(");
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
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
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
