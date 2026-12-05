//! The gates: every check CI runs, in one list, so local runs and CI can't drift apart.

use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::{layers, say, skill_eval, spec_evidence, tidy};

/// Whether to stop at the first failing gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// `cargo xtask ci`: fail fast.
    StopAtFirstFailure,
    /// `cargo xtask evidence`: run everything and record every result.
    RunEverything,
}

/// The outcome of one gate.
#[derive(Debug)]
pub(crate) struct GateResult {
    pub(crate) name: &'static str,
    pub(crate) passed: bool,
    pub(crate) seconds: f64,
}

/// What a gate runs.
enum Check {
    /// An external program with arguments and extra environment variables.
    Program {
        program: &'static str,
        args: &'static [&'static str],
        env: &'static [(&'static str, &'static str)],
    },
    /// One of the checks implemented in this crate.
    Internal(fn(&Path) -> Result<(), String>),
}

/// Every gate, in the order CI runs them; local runs and CI share this one list.
const GATES: &[(&str, Check)] = &[
    (
        "fmt",
        Check::Program {
            program: "cargo",
            args: &["fmt", "--all", "--check"],
            env: &[],
        },
    ),
    (
        "clippy",
        Check::Program {
            program: "cargo",
            args: &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
            env: &[],
        },
    ),
    (
        "test",
        Check::Program {
            program: "cargo",
            args: &["nextest", "run", "--workspace", "--locked"],
            env: &[],
        },
    ),
    (
        "doctest",
        Check::Program {
            program: "cargo",
            args: &["test", "--workspace", "--doc", "--locked"],
            env: &[],
        },
    ),
    (
        "rustdoc",
        Check::Program {
            program: "cargo",
            args: &["doc", "--workspace", "--no-deps", "--locked"],
            env: &[("RUSTDOCFLAGS", "-D warnings")],
        },
    ),
    (
        "deny",
        Check::Program {
            program: "cargo",
            args: &["deny", "--locked", "check"],
            env: &[],
        },
    ),
    (
        "machete",
        // Called directly: run as `cargo machete`, it reads its own name as a path.
        Check::Program {
            program: "cargo-machete",
            args: &[],
            env: &[],
        },
    ),
    (
        "typos",
        Check::Program {
            program: "typos",
            args: &[],
            env: &[],
        },
    ),
    (
        "replay-check",
        Check::Program {
            program: "cargo",
            args: &[
                "run",
                "--quiet",
                "--locked",
                "--package",
                "cli",
                "--",
                "replay-check",
                "contracts/ledger",
                "contracts/events/ledger/v1",
            ],
            env: &[],
        },
    ),
    ("layers", Check::Internal(layers::check)),
    ("tidy", Check::Internal(tidy::check)),
    ("spec-evidence", Check::Internal(spec_evidence::check)),
    ("skill-eval", Check::Internal(skill_eval::check)),
];

/// Runs the gates and returns the result of every gate that ran.
pub(crate) fn run_all(root: &Path, mode: Mode) -> Vec<GateResult> {
    let mut results = Vec::new();
    for (name, check) in GATES {
        say(&format!("== {name}"));
        let started = Instant::now();
        let outcome = run_one(root, check);
        let passed = outcome.is_ok();
        if let Err(message) = outcome {
            say(&format!("!! {name} failed: {message}"));
        }
        results.push(GateResult {
            name,
            passed,
            seconds: started.elapsed().as_secs_f64(),
        });
        if !passed && mode == Mode::StopAtFirstFailure {
            break;
        }
    }
    results
}

/// Turns gate results into one verdict.
///
/// # Errors
///
/// Returns the names of the failed gates when any gate failed.
pub(crate) fn verdict(results: &[GateResult]) -> Result<(), String> {
    let failed: Vec<&str> = results
        .iter()
        .filter(|r| !r.passed)
        .map(|r| r.name)
        .collect();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("failed gates: {}", failed.join(", ")))
    }
}

fn run_one(root: &Path, check: &Check) -> Result<(), String> {
    match check {
        Check::Internal(function) => function(root),
        Check::Program { program, args, env } => {
            let status = Command::new(program)
                .args(*args)
                .envs(env.iter().copied())
                .current_dir(root)
                .status()
                .map_err(|error| {
                    format!("could not start `{program}` ({error}); see README for tools")
                })?;
            if status.success() {
                Ok(())
            } else {
                Err(format!(
                    "`{program} {}` exited with {status}",
                    args.join(" ")
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{Check, GATES, GateResult, Mode, run_all, run_one, verdict};

    /// An empty folder outside any Cargo workspace, where every gate fails fast.
    fn empty_repo(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-gates-{name}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create scratch repo");
        root
    }

    fn passed(name: &'static str) -> GateResult {
        GateResult {
            name,
            passed: true,
            seconds: 0.0,
        }
    }

    fn failed(name: &'static str) -> GateResult {
        GateResult {
            passed: false,
            ..passed(name)
        }
    }

    #[test]
    fn the_verdict_names_every_failed_gate() {
        let results = [
            passed("fmt"),
            failed("clippy"),
            passed("test"),
            failed("tidy"),
        ];
        assert_eq!(
            verdict(&results),
            Err("failed gates: clippy, tidy".to_owned())
        );
        assert_eq!(verdict(&[passed("fmt")]), Ok(()));
    }

    #[test]
    fn ci_mode_stops_at_the_first_failure() {
        let root = empty_repo("stop");
        let results = run_all(&root, Mode::StopAtFirstFailure);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let names: Vec<(&str, bool)> = results.iter().map(|r| (r.name, r.passed)).collect();
        assert_eq!(names, [("fmt", false)]);
    }

    #[test]
    fn evidence_mode_runs_every_gate_in_order() {
        let root = empty_repo("everything");
        let results = run_all(&root, Mode::RunEverything);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let names: Vec<&str> = results.iter().map(|r| r.name).collect();
        let expected: Vec<&str> = GATES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, expected);
        assert!(!results[0].passed);
    }

    fn refuse(_root: &Path) -> Result<(), String> {
        Err("refused".to_owned())
    }

    #[test]
    fn a_gate_fails_when_its_check_fails() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(
            run_one(root, &Check::Internal(refuse)),
            Err("refused".to_owned())
        );
        let failing = Check::Program {
            program: "cargo",
            args: &["no-such-subcommand"],
            env: &[],
        };
        let message = run_one(root, &failing).expect_err("an unknown cargo command fails");
        assert!(
            message.starts_with("`cargo no-such-subcommand` exited with"),
            "{message}"
        );
        let missing = Check::Program {
            program: "no-such-program-for-xtask",
            args: &[],
            env: &[],
        };
        let message = run_one(root, &missing).expect_err("a missing program fails");
        assert!(
            message.starts_with("could not start `no-such-program-for-xtask`"),
            "{message}"
        );
        let passing = Check::Program {
            program: "cargo",
            args: &["--version"],
            env: &[],
        };
        assert_eq!(run_one(root, &passing), Ok(()));
    }
}
