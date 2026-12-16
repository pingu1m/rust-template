//! Tests that the Claude Code hooks in `.claude/hooks/` do what `.claude/settings.json` relies on:
//! they check the tree the session is in (a worktree included), the Bash guard refuses the ways of
//! skipping git hooks, and the Stop hook lets a session stop after three red runs in a row.
//! Each test runs the real script against a scratch repository with a fake `cargo` first on `PATH`.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    /// A fake `cargo` that records where it ran and fails while a `fail` file sits beside it.
    const FAKE_CARGO: &str = "#!/bin/sh\npwd -P >> \"$(dirname \"$0\")/ran-in\"\n\
                              [ -e \"$(dirname \"$0\")/fail\" ] && { echo 'clippy: red'; exit 1; }\n\
                              exit 0\n";

    fn hook(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .join(".claude/hooks")
            .join(name)
    }

    /// A scratch folder with a fake `cargo` in `bin/`.
    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-hooks-{name}-{}", std::process::id()));
        let _ignored = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("bin")).expect("create bin");
        let cargo = root.join("bin/cargo");
        fs::write(&cargo, FAKE_CARGO).expect("write fake cargo");
        let made_executable = Command::new("chmod")
            .arg("+x")
            .arg(&cargo)
            .status()
            .is_ok_and(|status| status.success());
        assert!(made_executable);
        fs::canonicalize(&root).expect("canonical scratch path")
    }

    fn git(dir: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(arguments)
            .current_dir(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("run git");
        assert!(status.success(), "git {arguments:?}");
    }

    /// A git repository in `<scratch>/main` with one commit and an untracked Rust file.
    fn repository(scratch: &Path) -> PathBuf {
        let main = scratch.join("main");
        fs::create_dir_all(&main).expect("create main");
        git(&main, &["init", "-q"]);
        fs::write(main.join("README.md"), "x\n").expect("write README");
        git(&main, &["add", "README.md"]);
        git(&main, &["commit", "-q", "-m", "first"]);
        fs::write(main.join("lib.rs"), "fn f() {}\n").expect("write lib.rs");
        main
    }

    /// Runs a hook script with `input` on stdin, the fake `cargo` first on `PATH`.
    fn run(scratch: &Path, script: &str, input: &str, project: &Path) -> Output {
        let path = format!(
            "{}:{}",
            scratch.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut child = Command::new(hook(script))
            .env("PATH", path)
            .env("CLAUDE_PROJECT_DIR", project)
            .env("TMPDIR", scratch)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start hook");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("write hook input");
        child.wait_with_output().expect("hook finishes")
    }

    fn ran_in(scratch: &Path) -> Vec<String> {
        let ran = fs::read_to_string(scratch.join("bin/ran-in")).unwrap_or_default();
        let _ignored = fs::remove_file(scratch.join("bin/ran-in"));
        ran.lines().map(str::to_owned).collect()
    }

    #[test]
    fn stop_names_the_persistence_guide_when_a_new_migration_lacks_docs() {
        let scratch = scratch("migration-docs");
        let main = repository(&scratch);
        fs::remove_file(main.join("lib.rs")).expect("leave only the migration changed");
        fs::create_dir(main.join("docs")).expect("create docs");
        fs::write(main.join("docs/persistence.md"), "# Persistence\n").expect("write guide");
        git(&main, &["add", "docs/persistence.md"]);
        git(&main, &["commit", "-q", "-m", "track persistence guide"]);
        fs::create_dir(main.join("migrations")).expect("create migrations");
        fs::write(
            main.join("migrations/202612161200_notes.sql"),
            "CREATE TABLE notes (id INT);\n",
        )
        .expect("write migration");

        let stop = run(
            &scratch,
            "before-stop.sh",
            r#"{"session_id":"docs"}"#,
            &main,
        );
        let message = String::from_utf8_lossy(&stop.stderr);
        assert_eq!(stop.status.code(), Some(2), "{message}");
        assert!(message.contains("docs/persistence.md"), "{message}");
        assert!(message.contains("update-docs"), "{message}");
        fs::write(
            main.join("docs/persistence.md"),
            "# Persistence\nNotes use integer IDs.\n",
        )
        .expect("update guide");
        let fixed = run(
            &scratch,
            "before-stop.sh",
            r#"{"session_id":"docs"}"#,
            &main,
        );
        fs::remove_dir_all(&scratch).expect("remove scratch");
        assert_eq!(fixed.status.code(), Some(0));
    }

    #[test]
    fn the_edit_and_stop_hooks_check_the_worktree_the_session_is_in() {
        let scratch = scratch("worktree");
        let main = repository(&scratch);
        git(&main, &["worktree", "add", "-q", "../second"]);
        let second = scratch.join("second");
        fs::write(second.join("lib.rs"), "fn g() {}\n").expect("write lib.rs");
        let input = format!("{{\"session_id\":\"w\",\"cwd\":\"{}\"}}", second.display());
        let edit = run(&scratch, "after-edit.sh", &input, &main);
        let edit_ran = ran_in(&scratch);
        let stop = run(&scratch, "before-stop.sh", &input, &main);
        let stop_ran = ran_in(&scratch);
        let without_cwd = run(&scratch, "after-edit.sh", "{\"session_id\":\"w\"}", &main);
        let fallback_ran = ran_in(&scratch);
        fs::remove_dir_all(&scratch).expect("remove scratch");
        let second = second.display().to_string();
        assert_eq!(edit.status.code(), Some(0));
        assert_eq!(edit_ran, [second.clone(), second.clone()]);
        assert_eq!(stop.status.code(), Some(0));
        assert_eq!(stop_ran, [second]);
        assert_eq!(without_cwd.status.code(), Some(0));
        assert_eq!(fallback_ran.first(), Some(&main.display().to_string()));
    }

    #[test]
    fn the_stop_hook_lets_the_session_stop_after_three_red_runs_and_resets_on_green() {
        let scratch = scratch("loop");
        let main = repository(&scratch);
        let input = format!(
            "{{\"session_id\":\"loop-1\",\"cwd\":\"{}\"}}",
            main.display()
        );
        let other = format!(
            "{{\"session_id\":\"loop-2\",\"cwd\":\"{}\"}}",
            main.display()
        );
        fs::write(scratch.join("bin/fail"), "").expect("make cargo fail");
        let code = |output: &Output| output.status.code();
        let first = run(&scratch, "before-stop.sh", &input, &main);
        let second = run(&scratch, "before-stop.sh", &input, &main);
        let another_session = run(&scratch, "before-stop.sh", &other, &main);
        let third = run(&scratch, "before-stop.sh", &input, &main);
        fs::remove_file(scratch.join("bin/fail")).expect("make cargo pass");
        let green = run(&scratch, "before-stop.sh", &other, &main);
        fs::write(scratch.join("bin/fail"), "").expect("make cargo fail");
        let after_green = run(&scratch, "before-stop.sh", &other, &main);
        fs::remove_dir_all(&scratch).expect("remove scratch");
        assert_eq!(code(&first), Some(2));
        let reason = String::from_utf8_lossy(&first.stderr);
        assert!(reason.contains("cargo xtask fast failed"), "{reason}");
        assert!(reason.contains("clippy: red"), "{reason}");
        assert_eq!(code(&second), Some(2));
        assert_eq!(code(&another_session), Some(2));
        assert_eq!(code(&third), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&third.stderr).trim(),
            "Gate still red after 3 tries. Write the handoff in the plan and stop."
        );
        assert_eq!(code(&green), Some(0));
        assert_eq!(code(&after_green), Some(2), "a pass resets the count");
    }

    #[test]
    fn the_bash_guard_blocks_every_way_of_skipping_git_hooks() {
        let blocked = [
            "git commit --no-verify -m x",
            "git commit -m x --no-verify",
            "git commit -nm \\\"x\\\"",
            "git commit -n -m \\\"x\\\"",
            "HUSKY=0 git commit -m x",
            "SKIP=format git commit -m x",
            "git -c core.hooksPath=/dev/null commit -m x",
            "rm .git/hooks/pre-commit",
            "git push --no-verify origin main",
        ];
        let allowed = [
            "git commit -am \\\"x\\\"",
            "pytest -n auto",
            "cargo nextest run",
            "NEXT_SKIP=1 pnpm build",
        ];
        assert_eq!(blocked.len() + allowed.len(), 13);
        let scratch = scratch("guard");
        let verdict = |command: &str| {
            let input = format!(
                "{{\"session_id\":\"g\",\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":\"{command}\"}}}}"
            );
            run(&scratch, "before-bash.sh", &input, &scratch)
        };
        let blocked: Vec<(&str, Output)> = blocked.iter().map(|c| (*c, verdict(c))).collect();
        let allowed: Vec<(&str, Output)> = allowed.iter().map(|c| (*c, verdict(c))).collect();
        fs::remove_dir_all(&scratch).expect("remove scratch");
        for (command, output) in blocked {
            assert_eq!(output.status.code(), Some(2), "{command} should be blocked");
            let reason = String::from_utf8_lossy(&output.stderr);
            assert!(reason.starts_with("Blocked: "), "{reason}");
        }
        for (command, output) in allowed {
            assert_eq!(output.status.code(), Some(0), "{command} should be allowed");
        }
    }
}
