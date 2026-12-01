//! `cargo xtask layers`: crate dependencies must point inward, and the core must stay pure.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::say;

/// The parsed `xtask/layers.toml`.
#[derive(Debug, Default)]
struct Policy {
    layers: BTreeMap<String, u32>,
    forbidden: BTreeMap<String, Vec<String>>,
}

/// Checks every crate in `crates/` against `xtask/layers.toml`.
///
/// # Errors
///
/// Returns every violation found, one per line.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let text = fs::read_to_string(root.join("xtask/layers.toml"))
        .map_err(|e| format!("read layers.toml: {e}"))?;
    let policy = parse(&text);
    let mut problems = Vec::new();
    for crate_name in workspace_crates(root)? {
        let Some(&own_layer) = policy.layers.get(&crate_name) else {
            problems.push(format!("`{crate_name}` has no layer in xtask/layers.toml"));
            continue;
        };
        for dependency in dependencies(root, &crate_name, true)? {
            if let Some(&layer) = policy.layers.get(&dependency)
                && layer > own_layer
            {
                problems.push(format!(
                    "`{crate_name}` (layer {own_layer}) depends on `{dependency}` (layer {layer})"
                ));
            }
        }
        for banned in policy.forbidden.get(&crate_name).into_iter().flatten() {
            if dependencies(root, &crate_name, false)?.contains(banned) {
                problems.push(format!("`{crate_name}` reaches forbidden crate `{banned}`"));
            }
        }
    }
    if problems.is_empty() {
        say("layers: ok");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Reads the `name = number` and `name = ["a", "b"]` lines of the two sections.
fn parse(text: &str) -> Policy {
    let mut policy = Policy::default();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim().to_owned(), value.trim());
        match section {
            "layers" => {
                if let Ok(layer) = value.parse() {
                    policy.layers.insert(key, layer);
                }
            }
            "forbidden" => {
                let names = value.trim_matches(['[', ']']).split(',');
                let names = names
                    .map(|n| n.trim().trim_matches('"').to_owned())
                    .filter(|n| !n.is_empty());
                policy.forbidden.insert(key, names.collect());
            }
            _ => {}
        }
    }
    policy
}

/// The folder names in `crates/`, which are also the crate names.
fn workspace_crates(root: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(root.join("crates")).map_err(|e| format!("read crates/: {e}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("read crates/: {e}"))?;
        if entry.path().join("Cargo.toml").is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// The normal and build dependencies of a crate: direct only, or the whole tree.
fn dependencies(root: &Path, crate_name: &str, direct_only: bool) -> Result<Vec<String>, String> {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args(["tree", "--locked", "-p", crate_name, "-e", "normal,build"]);
    command.args(["--prefix", "none", "--format", "{p}"]);
    if direct_only {
        command.args(["--depth", "1"]);
    }
    let output = command
        .output()
        .map_err(|e| format!("run cargo tree: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo tree -p {crate_name}: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let names = text
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next());
    Ok(names.map(str::to_owned).collect())
}
