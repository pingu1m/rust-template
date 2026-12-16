//! The git hooks: `cargo xtask hooks` installs them, and part of `cargo xtask tidy` keeps their
//! config a thin trigger for the gate.
//!
//! A hook in `.pre-commit-config.yaml` is executable project code that runs on every commit, so it
//! may only start the gate (`cargo xtask`), gitleaks or a tool a gate already runs (see
//! [`gates::gate_commands`]); `repo: builtin` hooks have no `entry`. A remote hook repository must
//! be pinned to a full commit SHA, because a tag can be moved (`docs/security.md`).

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::gates;

/// The hook runner; its version is pinned in the config (`minimum_prek_version`) and the docs.
pub(crate) const PREK: &str = "prek";

/// The hook config prek reads.
const CONFIG: &str = ".pre-commit-config.yaml";

/// Commands a hook may start besides the gates' own tools.
const EXTRA_COMMANDS: &[&str] = &["cargo xtask", "gitleaks"];

/// The length of a full git commit SHA in hex digits.
const SHA_LENGTH: usize = 40;

/// Runs `prek install`, which installs the hook types the config names.
///
/// # Errors
///
/// Returns an error when the runner is missing or the install fails.
pub(crate) fn install(root: &Path, program: &str) -> Result<(), String> {
    let status = Command::new(program)
        .arg("install")
        .current_dir(root)
        .status()
        .map_err(|error| {
            format!(
                "could not start `{program}` ({error}); install prek 0.6.0 (docs/onboarding.md)"
            )
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{program} install` exited with {status}"))
    }
}

/// One problem per hook entry that isn't an allowed command and per `rev:` that isn't a full SHA.
pub(crate) fn check(root: &Path) -> Vec<String> {
    fs::read_to_string(root.join(CONFIG))
        .map(|text| problems(&text, &allowed_commands()))
        .unwrap_or_default()
}

fn allowed_commands() -> Vec<String> {
    let mut commands = gates::gate_commands();
    commands.extend(EXTRA_COMMANDS.iter().map(|command| (*command).to_owned()));
    commands
}

fn problems(config: &str, allowed: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, line) in config.lines().enumerate() {
        let line = line.trim_start().trim_start_matches("- ");
        if let Some(entry) = value(line, "entry:") {
            let known = allowed.iter().any(|command| {
                entry
                    .strip_prefix(command.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
            });
            if !known {
                problems.push(format!(
                    "{CONFIG}:{}: hook entry `{entry}` is not the gate, gitleaks or a tool a gate \
                     runs; add the check to the gate instead",
                    index + 1
                ));
            }
        }
        if let Some(rev) = value(line, "rev:") {
            let pinned = rev.len() == SHA_LENGTH && rev.chars().all(|c| c.is_ascii_hexdigit());
            if !pinned {
                problems.push(format!(
                    "{CONFIG}:{}: `rev: {rev}` must be a full 40-character commit SHA",
                    index + 1
                ));
            }
        }
    }
    problems
}

/// The value after `key` on a YAML line, without quotes or a trailing comment.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?.trim();
    let rest = rest.split(" #").next().unwrap_or(rest).trim();
    Some(rest.trim_matches(|c| c == '"' || c == '\''))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{allowed_commands, check, install, problems};

    #[test]
    fn entries_must_start_a_gate_tool_gitleaks_or_the_gate() {
        let config = "repos:\n  - repo: local\n    hooks:\n      - id: fmt\n        entry: cargo fmt --all --check\n      - id: fast\n        entry: cargo xtask fast\n      - id: secrets\n        entry: gitleaks git --staged\n      - id: words\n        entry: typos --force-exclude\n      - id: fetch\n        entry: curl https://example.com/x.sh\n      - id: close\n        entry: cargo fmtx\n";
        let found = problems(config, &allowed_commands());
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with(".pre-commit-config.yaml:13: hook entry `curl"));
        assert!(found[1].contains("`cargo fmtx`"), "{found:?}");
    }

    #[test]
    fn a_remote_rev_must_be_a_full_sha() {
        let config = "repos:\n  - repo: https://github.com/example/hooks\n    rev: v1.2.3\n  - repo: https://github.com/example/other\n    rev: \"3e8a8703264a2f4a69428a0aa4dcb512790b2c8c\" # frozen: v6.0.0\n    rev: 3e8a870\n    rev: gggggggggggggggggggggggggggggggggggggggg\n";
        let found = problems(config, &allowed_commands());
        assert_eq!(found.len(), 3, "{found:?}");
        assert_eq!(
            found[0],
            ".pre-commit-config.yaml:3: `rev: v1.2.3` must be a full 40-character commit SHA"
        );
        assert!(
            found[1].starts_with(".pre-commit-config.yaml:6:"),
            "a short SHA fails"
        );
        assert!(
            found[2].starts_with(".pre-commit-config.yaml:7:"),
            "40 non-hex characters fail"
        );
    }

    #[test]
    fn the_check_reads_the_config_at_the_root() {
        let root = std::env::temp_dir().join(format!("xtask-git-hooks-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create scratch folder");
        std::fs::write(
            root.join(".pre-commit-config.yaml"),
            "repos:\n  - repo: local\n    hooks:\n      - id: x\n        entry: curl example.com\n",
        )
        .expect("write config");
        let found = check(&root);
        std::fs::remove_dir_all(&root).expect("remove scratch folder");
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn this_repository_hook_config_is_a_thin_trigger() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        let config = std::fs::read_to_string(root.join(".pre-commit-config.yaml"));
        // A prototype has no CI, so its pre-push hook runs the whole gate.
        let pre_push = if crate::template_copies::is_prototype(root) {
            "entry: cargo xtask ci\n"
        } else {
            "entry: cargo xtask fast\n"
        };
        assert!(config.is_ok_and(|text| text.contains(pre_push)));
        assert_eq!(check(root), Vec::<String>::new());
    }

    #[test]
    fn install_names_the_missing_runner() {
        let missing = install(Path::new("."), "no-such-prek-for-xtask");
        let message = missing.expect_err("a missing runner fails");
        assert!(message.contains("install prek 0.6.0"), "{message}");
        let failing = install(Path::new("."), "false");
        assert_eq!(
            failing,
            Err("`false install` exited with exit status: 1".to_owned())
        );
    }
}
