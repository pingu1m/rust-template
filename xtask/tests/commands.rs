//! The command-line dispatch: each command reaches its own function.

use std::io;
use std::process::{Command, Output};

fn xtask(arguments: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(arguments)
        .output()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn evidence_bundle_rejects_a_malformed_job_result() {
    let output = xtask(&["evidence-bundle", "gate"]).expect("run xtask");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("xtask evidence-bundle: `gate` is not name=result"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn skill_eval_grades_the_named_workspace() {
    let output = xtask(&["skill-eval", "/nonexistent-skill-eval-workspace"]).expect("run xtask");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("xtask skill-eval: read /nonexistent-skill-eval-workspace"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_unknown_command_prints_the_usage_and_fails() {
    let output = xtask(&["no-such-command"]).expect("run xtask");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("usage: cargo xtask"));
}

#[test]
fn help_and_no_command_print_the_usage_and_succeed() {
    for arguments in [&["--help"][..], &[][..]] {
        let output = xtask(arguments).expect("run xtask");
        assert!(output.status.success(), "{arguments:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).starts_with("usage: cargo xtask"),
            "{arguments:?}"
        );
    }
}

#[test]
fn ci_reports_each_gate_and_fails_on_the_first_failure() {
    // Without a PATH no gate program can start, so the first gate fails at once.
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("ci")
        .env("PATH", "")
        .output()
        .expect("run xtask");
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with("== fmt\n!! fmt failed: could not start `cargo`"),
        "{stdout}"
    );
    assert_eq!(stderr(&output), "xtask ci: failed gates: fmt\n");
}
