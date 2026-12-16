//! `cargo xtask evidence`: run every gate and write a machine-readable record of the result.
//!
//! The record binds the results to the exact commit, toolchain, lockfile and human-owned policy
//! files (intent, gate code and configuration, the agent harness, CI and the supply chain) by their
//! git object ids. CI uploads it and signs it with an artifact attestation; a merge bot checks it
//! instead of trusting a green badge. `cargo xtask evidence-bundle` adds the other required jobs.
//! The format is a small subset of the `rust-pr-evidence/v1` schema described in the README.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::gates::{self, GateResult, Mode};
use crate::say;

/// Paths whose exact content the evidence records: intent, the gates and their configuration, the
/// agent harness, CI and the supply chain.
const POLICY_PATHS: &[&str] = &[
    "contracts",
    "specs",
    "verification",
    "crates/domain/src/proofs.rs",
    "fuzz",
    "xtask",
    "xtask/layers.toml",
    "clippy.toml",
    "_typos.toml",
    ".config/nextest.toml",
    ".cargo/config.toml",
    ".cargo/mutants.toml",
    ".claude",
    ".agents",
    "AGENTS.md",
    "CLAUDE.md",
    ".github/workflows",
    ".github/CODEOWNERS",
    ".github/append-only-bootstrap.txt",
    "renovate.json",
    "rust-toolchain.toml",
    "deny.toml",
    "Cargo.toml",
];

/// Runs every gate, writes `target/evidence/evidence.json`, and fails if any gate failed.
///
/// # Errors
///
/// Returns an error when a gate failed or the file could not be written.
pub(crate) fn write(root: &Path) -> Result<(), String> {
    let results = gates::run_all(root, Mode::RunEverything);
    let verdict = gates::verdict(&results);
    let json = render(root, &results, &verdict);
    let dir = root.join("target/evidence");
    fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let path = dir.join("evidence.json");
    fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
    say(&format!("evidence: wrote {}", path.display()));
    verdict
}

fn render(root: &Path, results: &[GateResult], verdict: &Result<(), String>) -> String {
    let mut out = String::from("{\n  \"schema\": \"rust-pr-evidence/v1-lite\",\n");
    let dirty = !git(root, &["status", "--porcelain"]).is_empty();
    let _ = writeln!(
        out,
        "  \"change\": {{ \"commit\": {}, \"tree\": {}, \"dirty\": {dirty} }},",
        quote(&git(root, &["rev-parse", "HEAD"])),
        quote(&git(root, &["rev-parse", "HEAD^{tree}"]))
    );
    let _ = writeln!(
        out,
        "  \"environment\": {{ \"rustc\": {}, \"cargo\": {}, \"cargo_lock\": {} }},",
        quote(&tool_version("rustc")),
        quote(&tool_version("cargo")),
        quote(&git(root, &["hash-object", "Cargo.lock"]))
    );
    out.push_str("  \"policy\": {");
    for (index, path) in POLICY_PATHS.iter().enumerate() {
        let id = git(root, &["rev-parse", &format!("HEAD:{path}")]);
        let separator = if index == 0 { " " } else { ", " };
        let _ = write!(out, "{separator}{}: {}", quote(path), quote(&id));
    }
    out.push_str(" },\n  \"gates\": [\n");
    for (index, result) in results.iter().enumerate() {
        let comma = if index + 1 == results.len() { "" } else { "," };
        let status = if result.passed { "passed" } else { "failed" };
        let _ = writeln!(
            out,
            "    {{ \"name\": {}, \"result\": \"{status}\", \"seconds\": {:.1} }}{comma}",
            quote(result.name),
            result.seconds
        );
    }
    let _ = write!(
        out,
        "  ],\n  \"result\": \"{}\"\n}}\n",
        if verdict.is_ok() { "passed" } else { "failed" }
    );
    out
}

/// Runs git and returns trimmed stdout, or an empty string when git fails.
pub(crate) fn git(root: &Path, args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn tool_version(program: &str) -> String {
    Command::new(program)
        .arg("--version")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// Quotes a string as JSON.
pub(crate) fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            control if control.is_control() => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(control));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::{quote, render, tool_version};
    use crate::gates::GateResult;

    #[test]
    fn the_evidence_records_each_gate_and_the_verdict() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        let results = [GateResult {
            name: "fmt",
            passed: true,
            seconds: 0.5,
        }];
        let passed = render(root, &results, &Ok(()));
        assert!(
            passed.contains("\"schema\": \"rust-pr-evidence/v1-lite\""),
            "{passed}"
        );
        assert!(
            passed.contains("{ \"name\": \"fmt\", \"result\": \"passed\", \"seconds\": 0.5 }"),
            "{passed}"
        );
        assert!(
            passed.trim_end().ends_with("\"result\": \"passed\"\n}"),
            "{passed}"
        );
        let failed = render(root, &results, &Err("clippy".to_owned()));
        assert!(
            failed.trim_end().ends_with("\"result\": \"failed\"\n}"),
            "{failed}"
        );
    }

    #[test]
    fn the_evidence_records_a_dirty_tree_every_gate_and_each_policy_path() {
        let root = std::env::temp_dir().join(format!("xtask-evidence-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create scratch repo");
        let initialised = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .status()
            .expect("run git init");
        assert!(initialised.success());
        let results = [
            GateResult {
                name: "fmt",
                passed: true,
                seconds: 0.5,
            },
            GateResult {
                name: "clippy",
                passed: false,
                seconds: 1.0,
            },
        ];
        let clean = render(&root, &results, &Ok(()));
        fs::write(root.join("new.txt"), "untracked\n").expect("write untracked file");
        let dirty = render(&root, &results, &Ok(()));
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert!(clean.contains("\"dirty\": false"), "{clean}");
        assert!(dirty.contains("\"dirty\": true"), "{dirty}");
        assert!(
            clean.contains("\"policy\": { \"contracts\": \"\", \"specs\": \"\","),
            "{clean}"
        );
        assert!(
            clean.contains(
                "{ \"name\": \"fmt\", \"result\": \"passed\", \"seconds\": 0.5 },\n    \
                 { \"name\": \"clippy\", \"result\": \"failed\", \"seconds\": 1.0 }\n  ],"
            ),
            "{clean}"
        );
        assert!(clean.contains("\"rustc\": \"rustc "), "{clean}");
    }

    #[test]
    fn a_tool_version_is_its_version_line() {
        assert!(tool_version("rustc").starts_with("rustc "));
        assert!(tool_version("cargo").starts_with("cargo "));
        assert_eq!(tool_version("no-such-program-for-xtask"), "");
    }

    #[test]
    fn quoting_escapes_quotes_backslashes_and_control_characters() {
        assert_eq!(
            quote("a\"b\\c\nd\te\u{1}"),
            "\"a\\\"b\\\\c\\nd\\u0009e\\u0001\""
        );
    }
}
