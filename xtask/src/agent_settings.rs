//! Tests that `.claude/settings.json` protects what `AGENTS.md` promises.
//!
//! Claude Code checks `Edit` and `Write` separately, so a path denied only for `Edit` can still be
//! overwritten whole. These tests keep the two lists in step and every no-go path behind both.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The heading of the `AGENTS.md` section that lists the paths only a human changes.
    const NO_GO_HEADING: &str = "## No-go zones";

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    fn read(relative: &str) -> String {
        fs::read_to_string(repo_root().join(relative)).expect(relative)
    }

    /// The quoted entries of one permission list in `settings.json`, such as `"deny"`.
    fn permission_list(settings: &str, list: &str) -> Vec<String> {
        let opening = format!("\"{list}\": [");
        let start = settings.find(&opening).expect(list) + opening.len();
        let body = &settings[start..];
        let end = body.find(']').expect("list ends");
        body[..end]
            .lines()
            .map(|line| line.trim().trim_end_matches(',').trim_matches('"'))
            .filter(|entry| !entry.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// The backticked file and directory names in the no-go section of `AGENTS.md`.
    fn no_go_paths(agents: &str) -> Vec<String> {
        let start = agents.find(NO_GO_HEADING).expect("no-go section");
        let section = &agents[start + NO_GO_HEADING.len()..];
        let section = &section[..section.find("\n## ").unwrap_or(section.len())];
        section
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|token| !token.contains(' '))
            .map(str::to_owned)
            .collect()
    }

    /// The permission pattern for a repository path; a trailing `/` means the whole directory.
    fn pattern(path: &str) -> String {
        if path.ends_with('/') {
            format!("./{path}**")
        } else {
            format!("./{path}")
        }
    }

    #[test]
    fn every_no_go_path_is_denied_for_edit_and_write() {
        let deny = permission_list(&read(".claude/settings.json"), "deny");
        let paths = no_go_paths(&read("AGENTS.md"));
        assert!(paths.contains(&"deny.toml".to_owned()), "{paths:?}");
        for path in paths {
            for tool in ["Edit", "Write"] {
                let entry = format!("{tool}({})", pattern(&path));
                assert!(deny.contains(&entry), "deny list lacks {entry}");
            }
        }
    }

    #[test]
    fn every_edit_rule_has_a_matching_write_rule() {
        let settings = read(".claude/settings.json");
        for list in ["ask", "deny"] {
            let entries = permission_list(&settings, list);
            for edit in entries.iter().filter(|entry| entry.starts_with("Edit(")) {
                let write = edit.replacen("Edit(", "Write(", 1);
                assert!(
                    entries.contains(&write),
                    "{list} list has {edit} but not {write}"
                );
            }
        }
    }

    #[test]
    fn no_go_paths_skip_commands_and_mark_directories() {
        let agents = "## No-go zones\n\n- `deny.toml`, `.github/`.\n- Merging (`gh pr merge`).\n\n## Git\n- `other.toml`\n";
        assert_eq!(no_go_paths(agents), ["deny.toml", ".github/"]);
        assert_eq!(pattern(".github/"), "./.github/**");
    }
}
