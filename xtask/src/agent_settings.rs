//! Tests that `.claude/settings.json` and `.github/CODEOWNERS` protect what the docs promise.
//!
//! Claude Code checks `Edit` and `Write` separately, so a path denied only for `Edit` can still be
//! overwritten whole. These tests keep the two lists in step, every no-go path in `AGENTS.md`
//! behind both, and every lane-D path in `docs/trusted-merge.md` behind CODEOWNERS and an `ask` or
//! `deny` entry for both tools. A project made with Copier doesn't have the template-only paths
//! (`copier.yml`), so its CODEOWNERS doesn't name them.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The heading of the `AGENTS.md` section that lists the paths only a human changes.
    const NO_GO_HEADING: &str = "## No-go zones";

    /// The heading of the `docs/trusted-merge.md` section that lists the human-owned paths.
    const LANE_D_HEADING: &str = "### Lane-D paths";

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

    /// The backticked paths on the bullet lines of the lane-D section of `trusted-merge.md`.
    fn lane_d_paths(doc: &str) -> Vec<String> {
        let start = doc.find(LANE_D_HEADING).expect("lane-D section");
        let section = &doc[start + LANE_D_HEADING.len()..];
        let section = &section[..section.find("\n#").unwrap_or(section.len())];
        section
            .lines()
            .filter(|line| line.starts_with("- "))
            .flat_map(|line| line.split('`').skip(1).step_by(2))
            .map(str::to_owned)
            .collect()
    }

    /// Whether a CODEOWNERS pattern (`/dir/` or `/file`) covers a repository path.
    fn owned(codeowners: &str, path: &str) -> bool {
        codeowners
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .filter_map(|pattern| pattern.strip_prefix('/'))
            .any(|pattern| path == pattern || (pattern.ends_with('/') && path.starts_with(pattern)))
    }

    /// Whether a permission list has `tool` on the path itself or on a directory holding it.
    fn guarded(entries: &[String], tool: &str, path: &str) -> bool {
        entries.iter().any(|entry| {
            let Some(target) = entry
                .strip_prefix(&format!("{tool}(./"))
                .and_then(|rest| rest.strip_suffix(')'))
            else {
                return false;
            };
            match target.strip_suffix("**") {
                Some(dir) => path.starts_with(dir),
                None => target == path,
            }
        })
    }

    #[test]
    fn every_lane_d_path_is_owned_and_guarded_for_edit_and_write() {
        let settings = read(".claude/settings.json");
        let mut guards = permission_list(&settings, "ask");
        guards.extend(permission_list(&settings, "deny"));
        let codeowners = read(".github/CODEOWNERS");
        let paths = lane_d_paths(&read("docs/trusted-merge.md"));
        let left_in_the_template = crate::template_copies::paths_left_in_the_template(&repo_root());
        assert!(paths.contains(&".mcp.json".to_owned()), "{paths:?}");
        for path in paths {
            assert!(
                owned(&codeowners, &path) || left_in_the_template.contains(&path.as_str()),
                "CODEOWNERS lacks {path}"
            );
            for tool in ["Edit", "Write"] {
                assert!(
                    guarded(&guards, tool, &path),
                    "settings.json neither asks nor denies {tool} on {path}"
                );
            }
        }
    }

    #[test]
    fn lane_d_helpers_read_bullets_and_cover_directories() {
        let doc = "### Lane-D paths\n\nSee `intro/file`.\n- Agent: `.claude/`, `AGENTS.md`\n\n## Next\n- `later`\n";
        assert_eq!(lane_d_paths(doc), [".claude/", "AGENTS.md"]);
        let codeowners = "# comment\n/.github/   @owner\n/AGENTS.md @owner\n";
        assert!(owned(codeowners, ".github/workflows/"));
        assert!(owned(codeowners, "AGENTS.md"));
        assert!(!owned(codeowners, "AGENTS.md.bak"));
        let entries = [
            "Edit(./.github/**)".to_owned(),
            "Write(./AGENTS.md)".to_owned(),
        ];
        assert!(guarded(&entries, "Edit", ".github/CODEOWNERS"));
        assert!(guarded(&entries, "Write", "AGENTS.md"));
        assert!(!guarded(&entries, "Write", ".github/CODEOWNERS"));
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
    fn the_bash_guard_runs_before_every_shell_command_and_skipping_hooks_is_denied() {
        let settings = read(".claude/settings.json");
        let start = settings
            .find("\"PreToolUse\": [")
            .expect("a PreToolUse hook");
        let entry = &settings[start..];
        let entry = &entry[..entry.find(']').expect("the entry ends")];
        assert!(entry.contains("\"matcher\": \"Bash\""), "{entry}");
        assert!(entry.contains(".claude/hooks/before-bash.sh"), "{entry}");
        let deny = permission_list(&settings, "deny");
        for rule in [
            "Bash(git commit --no-verify:*)",
            "Bash(git commit -n:*)",
            "Bash(git push --no-verify:*)",
        ] {
            assert!(deny.contains(&rule.to_owned()), "deny list lacks {rule}");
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
