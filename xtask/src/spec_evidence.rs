//! `cargo xtask spec-evidence`: every invariant in `specs/` must name evidence that exists.
//!
//! In each spec package, the table whose header has an `Evidence` column lists invariants. Every
//! row must name at least one piece of evidence in backticks: a test or Kani harness function
//! (which must exist as `fn name` under `crates/`) or a path (which must exist in the repository).
//! A spec that promises an invariant nothing checks fails the gate. Every spec must also contain a
//! `replay-matches` invariant, because every domain in this template is event-sourced.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::say;

/// The invariant every spec package must contain: replaying the event log reproduces the state.
const REQUIRED_INVARIANT: &str = "replay-matches";

/// Checks every `specs/*.md` except `README.md`.
///
/// # Errors
///
/// Returns every invariant without evidence and every named piece of evidence that doesn't exist.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let functions = function_names(&root.join("crates"))?;
    let mut problems = Vec::new();
    let mut invariants = 0_usize;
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
            problems.push(format!(
                "{shown}: missing the `{REQUIRED_INVARIANT}` invariant (every domain is event-sourced)"
            ));
        }
        for (id, evidence) in rows {
            invariants = invariants.saturating_add(1);
            let names = backticked(&evidence);
            if names.is_empty() {
                problems.push(format!("{shown}: invariant `{id}` names no evidence"));
            }
            for name in names {
                let exists = if name.contains('/') {
                    root.join(&name).exists()
                } else {
                    functions.contains(&name)
                };
                if !exists {
                    problems.push(format!(
                        "{shown}: invariant `{id}` cites `{name}`, which does not exist"
                    ));
                }
            }
        }
    }
    if problems.is_empty() {
        say(&format!("spec-evidence: ok ({invariants} invariants)"));
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The `(invariant id, evidence cell)` pairs from tables that have an `Evidence` column.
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
            None => evidence_column = cells.iter().position(|cell| *cell == "Evidence"),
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

fn spec_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        let is_markdown = path.extension().is_some_and(|ext| ext == "md");
        if is_markdown && path.file_name().is_some_and(|name| name != "README.md") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Every `fn name` declared in a `.rs` file under `dir`.
fn function_names(dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut names = BTreeSet::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        if path.is_dir() && path.file_name().is_some_and(|name| name != "target") {
            names.extend(function_names(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text =
                fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
            for declaration in text.split("fn ").skip(1) {
                let name: String = declaration
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    names.insert(name);
                }
            }
        }
    }
    Ok(names)
}
