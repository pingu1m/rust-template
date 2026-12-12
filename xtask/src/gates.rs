//! The gates: every check CI runs, in one list, so local runs and CI can't drift apart.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::{layers, plan_tier, say, skill_eval, spec_ears, spec_evidence, tidy};

/// The migration linter; CI's `store-integration` job runs the same pinned release.
const SQUAWK: &str = "squawk";

/// Where the store migrations live.
const MIGRATIONS: &str = "migrations";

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
    /// The migration linter, run on every migration when the program is installed.
    MigrationLint { program: &'static str },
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
        "shear",
        // Parses the sources, so it finds unused dependencies machete's text search misses.
        Check::Program {
            program: "cargo",
            args: &["shear"],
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
    ("squawk", Check::MigrationLint { program: SQUAWK }),
    ("replay-check", Check::Internal(replay_check)),
    ("layers", Check::Internal(layers::check)),
    ("tidy", Check::Internal(tidy::check)),
    ("spec-evidence", Check::Internal(spec_evidence::check)),
    ("spec-ears", Check::Internal(spec_ears::check)),
    ("plan-tier", Check::Internal(plan_tier::check)),
    ("skill-eval", Check::Internal(skill_eval::check)),
];

/// A tool a gate needs beyond the toolchain: the gate, the program and arguments that print the
/// tool's version, and how to install it (README, Tools).
type Tool = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
);

/// The tools the gates need beyond rustup's components; `ci` and `fast` check them before the
/// first build, so a missing tool fails in seconds, not at the end of a long run.
const TOOLS: &[Tool] = &[
    (
        "test",
        "cargo",
        &["nextest", "--version"],
        "cargo install --locked cargo-nextest",
    ),
    (
        "deny",
        "cargo",
        &["deny", "--version"],
        "cargo install --locked cargo-deny",
    ),
    (
        "machete",
        "cargo-machete",
        &["--version"],
        "cargo install --locked cargo-machete",
    ),
    (
        "shear",
        "cargo",
        &["shear", "--version"],
        "cargo install --locked cargo-shear@1.14.1",
    ),
    (
        "typos",
        "typos",
        &["--version"],
        "cargo install --locked typos-cli",
    ),
];

/// The gates `cargo xtask fast` runs: the Stop hook and the pre-push git hook call it, so a change
/// gets clippy, the tests and the dependency check in seconds; `ci` runs them again with the rest.
const FAST: &[&str] = &["clippy", "test", "shear"];

/// Runs the gates and returns the result of every gate that ran.
pub(crate) fn run_all(root: &Path, mode: Mode) -> Vec<GateResult> {
    run_gates(root, GATES.iter(), mode, TOOLS)
}

/// Runs the [`FAST`] gates, stopping at the first failure.
pub(crate) fn run_fast(root: &Path) -> Vec<GateResult> {
    let fast = GATES.iter().filter(|(name, _)| FAST.contains(name));
    run_gates(root, fast, Mode::StopAtFirstFailure, TOOLS)
}

/// The tools in `tools` that the named gates need and that don't run, each with its install line.
fn missing_tools(gates: &[&str], tools: &[Tool]) -> Vec<String> {
    tools
        .iter()
        .filter(|(gate, ..)| gates.contains(gate))
        .filter(|(_, program, args, _)| {
            !Command::new(program)
                .args(*args)
                .output()
                .is_ok_and(|output| output.status.success())
        })
        .map(|(gate, program, args, install)| {
            let shown = match args.first() {
                Some(subcommand) if *program == "cargo" => format!("cargo {subcommand}"),
                _ => (*program).to_owned(),
            };
            format!("{shown} (gate `{gate}`): {install}")
        })
        .collect()
}

/// The commands a gate starts, as a hook would spell them: `cargo <subcommand>` or the program.
pub(crate) fn gate_commands() -> Vec<String> {
    GATES
        .iter()
        .filter_map(|(_, check)| match check {
            Check::Program { program, args, .. } if *program == "cargo" => {
                args.first().map(|subcommand| format!("cargo {subcommand}"))
            }
            Check::Program { program, .. } | Check::MigrationLint { program } => {
                Some((*program).to_owned())
            }
            Check::Internal(_) => None,
        })
        .collect()
}

/// Runs `gates` in order. Before a fail-fast run in a Cargo workspace, every tool the gates need
/// is checked first and each missing one named, so the run stops before the first build instead
/// of after the slow gates. `evidence` records every gate, so it runs them all regardless.
fn run_gates<'a>(
    root: &Path,
    gates: impl Iterator<Item = &'a (&'static str, Check)>,
    mode: Mode,
    tools: &[Tool],
) -> Vec<GateResult> {
    let gates: Vec<&(&'static str, Check)> = gates.collect();
    let mut results = Vec::new();
    if mode == Mode::StopAtFirstFailure && root.join("Cargo.toml").is_file() {
        let names: Vec<&str> = gates.iter().map(|(name, _)| *name).collect();
        let missing = missing_tools(&names, tools);
        if !missing.is_empty() {
            say(&format!(
                "!! preflight failed: missing tools, install each and rerun:\n   {}",
                missing.join("\n   ")
            ));
            results.push(GateResult {
                name: "preflight",
                passed: false,
                seconds: 0.0,
            });
            return results;
        }
    }
    for (name, check) in gates {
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

/// Lints every migration with `squawk` when it is installed; says so plainly when it isn't.
///
/// # Errors
///
/// Returns an error when squawk finds a problem or can't read the migrations.
fn lint_migrations(root: &Path, squawk: &str) -> Result<(), String> {
    let installed = Command::new(squawk)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !installed {
        say(
            "squawk: skipped, not on PATH (CI's store-integration job runs it; to run it here: \
             `uvx --from squawk-cli==2.74.0 squawk --assume-in-transaction migrations/*.sql`, or \
             `uv tool install squawk-cli==2.74.0` to put it on PATH)",
        );
        return Ok(());
    }
    let mut migrations: Vec<String> = fs::read_dir(root.join(MIGRATIONS))
        .map_err(|e| format!("read {MIGRATIONS}: {e}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sql"))
        .map(|path| path.display().to_string())
        .collect();
    migrations.sort();
    // sqlx runs each migration in its own transaction, so squawk may assume one.
    let mut arguments = vec!["--assume-in-transaction".to_owned()];
    arguments.extend(migrations);
    run_program(root, squawk, &arguments, &[])
}

/// Runs `replay-check` on the contract scenarios and the event corpus of every spec that is not
/// a draft: `contracts/<spec>/` and each version folder in `contracts/events/<spec>/`.
///
/// # Errors
///
/// Returns an error when a spec that is not a draft has no scenario folder, when there is
/// nothing to check, or when replay-check fails.
fn replay_check(root: &Path) -> Result<(), String> {
    let mut arguments: Vec<String> = [
        "run",
        "--quiet",
        "--locked",
        "--package",
        "cli",
        "--",
        "replay-check",
    ]
    .map(str::to_owned)
    .to_vec();
    arguments.extend(replay_check_paths(root)?);
    run_program(root, "cargo", &arguments, &[])
}

/// The scenario and corpus folders of every spec that is not a draft, relative to `root`.
///
/// A draft has no corpus: stored events come with the code that writes them, and a released spec
/// changes by `pending:` rows while it stays approved, so its histories are never skipped. The
/// replay-check program skips `*.scenario.pending` files in a folder.
///
/// # Errors
///
/// Returns an error when `specs/` can't be read, a draft has a corpus, a spec that is not a draft
/// has no `contracts/<spec>/` folder, or no spec has anything to check.
pub(crate) fn replay_check_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    for spec in spec_evidence::spec_files(&root.join("specs"))? {
        let text =
            fs::read_to_string(&spec).map_err(|e| format!("read {}: {e}", spec.display()))?;
        let name = spec
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let corpus = format!("contracts/events/{name}");
        if spec_evidence::is_draft(&text) {
            if root.join(&corpus).is_dir() {
                return Err(format!(
                    "specs/{name}.md is a draft but `{corpus}/` holds a corpus; keep a released \
                     spec approved and mark its new rows `pending:` \
                     (docs/spec-governance.md#changing-an-approved-spec)"
                ));
            }
            continue;
        }
        let scenarios = format!("contracts/{name}");
        if !root.join(&scenarios).is_dir() {
            return Err(format!(
                "specs/{name}.md is not a draft, so `{scenarios}/` must hold its scenarios"
            ));
        }
        paths.push(scenarios);
        let mut versions: Vec<String> = fs::read_dir(root.join(&corpus))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .map(|entry| format!("{corpus}/{}", entry.file_name().to_string_lossy()))
            .collect();
        versions.sort();
        paths.extend(versions);
    }
    if paths.is_empty() {
        return Err("no spec outside draft, so there is nothing to replay-check".to_owned());
    }
    Ok(paths)
}

fn run_one(root: &Path, check: &Check) -> Result<(), String> {
    match check {
        Check::Internal(function) => function(root),
        Check::MigrationLint { program } => lint_migrations(root, program),
        Check::Program { program, args, env } => {
            let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
            run_program(root, program, &args, env)
        }
    }
}

fn run_program(
    root: &Path,
    program: &str,
    args: &[String],
    env: &[(&str, &str)],
) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .envs(env.iter().copied())
        .current_dir(root)
        .status()
        .map_err(|error| format!("could not start `{program}` ({error}); see README for tools"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "`{program} {}` exited with {status}",
            args.join(" ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{
        Check, FAST, GATES, GateResult, Mode, TOOLS, gate_commands, missing_tools, replay_check,
        replay_check_paths, run_all, run_fast, run_gates, run_one, verdict,
    };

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
    fn a_missing_tool_is_named_before_any_gate_runs() {
        let root = empty_repo("preflight");
        fs::write(root.join("Cargo.toml"), "").expect("write a manifest");
        let tools = [
            ("fmt", "xtask-no-such-tool", &[][..], "install it"),
            ("clippy", "cargo", &["--version"][..], "comes with rustup"),
        ];
        let results = run_gates(&root, GATES.iter(), Mode::StopAtFirstFailure, &tools);
        let everything = run_gates(&root, GATES.iter().take(1), Mode::RunEverything, &tools);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let names: Vec<(&str, bool)> = results.iter().map(|r| (r.name, r.passed)).collect();
        assert_eq!(names, [("preflight", false)]);
        assert_eq!(everything.first().map(|r| r.name), Some("fmt"));
        assert_eq!(
            missing_tools(&["fmt", "clippy"], &tools),
            ["xtask-no-such-tool (gate `fmt`): install it"]
        );
        assert_eq!(missing_tools(&["clippy"], &tools), Vec::<String>::new());
    }

    #[test]
    fn every_tool_belongs_to_a_gate() {
        for (gate, ..) in TOOLS {
            assert!(GATES.iter().any(|(name, _)| name == gate), "{gate}");
        }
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

    #[test]
    fn fast_runs_its_gates_in_gate_order_and_stops_at_the_first_failure() {
        let names: Vec<&str> = GATES.iter().map(|(name, _)| *name).collect();
        let positions: Vec<usize> = FAST
            .iter()
            .map(|fast| names.iter().position(|name| name == fast).expect(fast))
            .collect();
        assert!(positions.is_sorted(), "{FAST:?} is out of gate order");
        let root = empty_repo("fast");
        let results = run_fast(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let ran: Vec<(&str, bool)> = results.iter().map(|r| (r.name, r.passed)).collect();
        assert_eq!(ran, [("clippy", false)]);
    }

    #[test]
    fn gate_commands_name_cargo_subcommands_and_programs() {
        let commands = gate_commands();
        for expected in [
            "cargo fmt",
            "cargo clippy",
            "cargo shear",
            "cargo-machete",
            "typos",
        ] {
            assert!(commands.contains(&expected.to_owned()), "{commands:?}");
        }
        assert!(!commands.iter().any(|command| command.contains("tidy")));
    }

    #[test]
    fn replay_check_reads_the_folders_of_every_spec_that_is_not_a_draft() {
        let root = empty_repo("replay-paths");
        for dir in [
            "specs",
            "contracts/kept",
            "contracts/events/kept/v1",
            "contracts/events/kept/v2",
            "contracts/planned",
        ] {
            fs::create_dir_all(root.join(dir)).expect("create folder");
        }
        fs::write(root.join("specs/kept.md"), "- **Status:** approved\n").expect("write spec");
        fs::write(root.join("specs/planned.md"), "- **Status:** draft\n").expect("write spec");
        fs::write(root.join("specs/_template.md"), "- **Status:** approved\n").expect("write");
        let found = replay_check_paths(&root);
        fs::write(root.join("specs/lost.md"), "- **Status:** approved\n").expect("write spec");
        let missing = replay_check_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(
            found,
            Ok(vec![
                "contracts/kept".to_owned(),
                "contracts/events/kept/v1".to_owned(),
                "contracts/events/kept/v2".to_owned(),
            ])
        );
        let problem = missing.expect_err("an approved spec needs scenarios");
        assert!(problem.contains("`contracts/lost/`"), "{problem}");
    }

    #[test]
    fn a_draft_spec_with_an_event_corpus_fails_replay_check() {
        let root = empty_repo("replay-draft-corpus");
        for dir in ["specs", "contracts/kept", "contracts/events/planned/v1"] {
            fs::create_dir_all(root.join(dir)).expect("create folder");
        }
        fs::write(root.join("specs/kept.md"), "- **Status:** approved\n").expect("write spec");
        fs::write(root.join("specs/planned.md"), "- **Status:** draft\n").expect("write spec");
        let found = replay_check_paths(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let problem = found.expect_err("a draft has no corpus");
        assert!(
            problem.starts_with(
                "specs/planned.md is a draft but `contracts/events/planned/` holds a corpus"
            ),
            "{problem}"
        );
    }

    #[test]
    fn replay_check_with_only_drafts_has_nothing_to_check_and_fails() {
        let root = empty_repo("replay-drafts");
        fs::create_dir_all(root.join("specs")).expect("create specs");
        fs::write(root.join("specs/planned.md"), "- **Status:** draft\n").expect("write spec");
        let found = replay_check_paths(&root);
        let gate = replay_check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert!(found.is_err(), "{found:?}");
        assert_eq!(gate, Err(found.expect_err("nothing to check")));
    }

    #[test]
    fn squawk_lints_every_migration_and_is_skipped_only_when_missing() {
        let root = empty_repo("squawk");
        fs::create_dir_all(root.join("migrations")).expect("create migrations");
        fs::write(root.join("migrations/0001_a.sql"), "SELECT 1;\n").expect("write");
        fs::write(root.join("migrations/notes.txt"), "not SQL\n").expect("write");
        let linter = root.join("fake-squawk");
        let script = "#!/bin/sh\n[ \"$1\" = --version ] && exit 0\n\
                      echo \"$@\" > \"$(dirname \"$0\")/arguments\"\n\
                      case \"$*\" in *notes.txt*) exit 1 ;; *0001_a.sql*) exit 0 ;; esac\nexit 1\n";
        fs::write(&linter, script).expect("write fake squawk");
        let made_executable = std::process::Command::new("chmod")
            .args(["+x", &linter.display().to_string()])
            .status()
            .is_ok_and(|status| status.success());
        let linter: &'static str = Box::leak(linter.display().to_string().into_boxed_str());
        let lint = |program: &'static str| run_one(&root, &Check::MigrationLint { program });
        let passing = lint(linter);
        let arguments = fs::read_to_string(root.join("arguments")).unwrap_or_default();
        fs::write(root.join("migrations/0002_b.sql"), "DROP TABLE x;\n").expect("write");
        fs::write(
            root.join("fake-squawk"),
            "#!/bin/sh\n[ \"$1\" = --version ] && exit 0\nexit 1\n",
        )
        .expect("write failing squawk");
        let failing = lint(linter);
        let missing = lint("no-such-squawk-for-xtask");
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert!(made_executable);
        assert_eq!(passing, Ok(()));
        assert!(
            arguments.starts_with("--assume-in-transaction "),
            "{arguments}"
        );
        assert!(arguments.contains("0001_a.sql"), "{arguments}");
        assert!(!arguments.contains("notes.txt"), "{arguments}");
        assert!(failing.is_err(), "{failing:?}");
        assert_eq!(missing, Ok(()));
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
