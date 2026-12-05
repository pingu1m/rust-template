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
