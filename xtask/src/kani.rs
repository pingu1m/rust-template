//! `cargo xtask kani`: the Kani proofs of the core, with CI's flags, under a time budget.
//!
//! Kani is for small pure rules that prove in seconds (`docs/deeper-verification.md`). This runner
//! adds what `cargo kani` alone does not do:
//!
//! - **A budget for the whole run.** Kani runs in its own process group, and when the budget runs
//!   out the whole group is killed. Killing only `cargo kani` (a `timeout` or `perl alarm` around
//!   it) leaves `cbmc` running, and one such proof used 57 GB and froze a machine.
//! - **Covers that count.** Kani reports a `kani::cover!` it cannot satisfy or reach and still
//!   says `VERIFICATION:- SUCCESSFUL` with exit code 0, so a harness whose assumptions rule out the
//!   case it claims to check passes. This runner reads Kani's log and fails on any such harness.
//!
//! `--slow` also proves the harnesses parked with `#[cfg_attr(kani_slow, kani::proof)]`, with a
//! longer limit. CI runs the `kani` action with [`KANI_ARGS`] and then `cargo xtask kani --covers
//! <log>` on its log.

use std::fs;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::sync::mpsc;
use std::time::Duration;

use crate::say;

/// The `cargo kani` arguments CI's `kani` job passes (a test keeps the two in step). A harness
/// gets two minutes on a CI runner, about half a minute on a laptop: a proof that needs more is
/// narrowed or parked.
pub(crate) const KANI_ARGS: &[&str] = &[
    "-p",
    "domain",
    "-Z",
    "function-contracts",
    "-Z",
    "stubbing",
    "-Z",
    "unstable-options",
    "--jobs",
    "--output-format",
    "terse",
    "--harness-timeout",
    "2m",
    "--log-file",
    LOG,
];

/// Where Kani writes each harness's result, relative to the repository root.
const LOG: &str = "target/kani/kani.log";

/// The per-harness limit for parked harnesses under `--slow`.
const SLOW_HARNESS_TIMEOUT: &str = "30m";

/// The budget for a whole run: the CI job's own limit.
const BUDGET: Duration = Duration::from_mins(30);

/// The budget for a `--slow` run, which proves every parked harness too.
const SLOW_BUDGET: Duration = Duration::from_hours(4);

/// Which harnesses a run proves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// The harnesses the `kani` job proves.
    Job,
    /// Those and the ones parked behind `--cfg kani_slow`.
    WithParked,
}

/// Runs `cargo xtask kani [--slow] [--harness NAME] | --covers LOG`.
///
/// # Errors
///
/// Returns an error for unknown arguments, a failing or over-budget run, or a harness with a
/// cover property Kani could not satisfy.
pub(crate) fn run(root: &Path, rest: &[String]) -> Result<(), String> {
    run_with(root, rest, "cargo")
}

/// [`run`] with `cargo` as the program that runs `kani`, so tests can stand in for it.
fn run_with(root: &Path, rest: &[String], cargo: &str) -> Result<(), String> {
    let mut scope = Scope::Job;
    let mut harness = None;
    let mut arguments = rest.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--slow" => scope = Scope::WithParked,
            "--harness" => harness = Some(arguments.next().ok_or("--harness needs a name")?),
            "--covers" => {
                let log = arguments.next().ok_or("--covers needs a log file")?;
                return check_log(&root.join(log));
            }
            other => {
                return Err(format!(
                    "unknown argument `{other}`; usage: cargo xtask kani [--slow] [--harness NAME] \
                     | --covers LOG"
                ));
            }
        }
    }
    let log = root.join(LOG);
    if let Some(dir) = log.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    // Kani writes no log, and still passes, in some failures; an old log must not stand in.
    if log.exists() {
        fs::remove_file(&log).map_err(|e| format!("remove {}: {e}", log.display()))?;
    }
    let mut command = Command::new(cargo);
    command
        .arg("kani")
        .args(kani_args(scope, harness.map(String::as_str)))
        .current_dir(root);
    let budget = match scope {
        Scope::Job => BUDGET,
        Scope::WithParked => {
            command.env("RUSTFLAGS", "--cfg kani_slow");
            SLOW_BUDGET
        }
    };
    let status = run_capped(&mut command, budget)?;
    if !status.success() {
        return Err(format!("cargo kani exited with {status}; details in {LOG}"));
    }
    check_log(&log)
}

/// The `cargo kani` arguments for one run: CI's, plus the parked harnesses' limit and a filter.
fn kani_args(scope: Scope, harness: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = KANI_ARGS.iter().map(|arg| (*arg).to_owned()).collect();
    if scope == Scope::WithParked
        && let Some(limit) = args.iter().position(|arg| arg == "--harness-timeout")
        && let Some(value) = args.get_mut(limit + 1)
    {
        SLOW_HARNESS_TIMEOUT.clone_into(value);
    }
    if let Some(name) = harness {
        args.extend(["--harness".to_owned(), name.to_owned()]);
    }
    args
}

/// Runs `command` in its own process group and kills the whole group when `budget` runs out.
///
/// # Errors
///
/// Returns an error when the command can't start or runs past its budget.
fn run_capped(command: &mut Command, budget: Duration) -> Result<ExitStatus, String> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not start {command:?}: {e}"))?;
    let id = child.id();
    let (done, finished) = mpsc::channel();
    std::thread::spawn(move || {
        let _ignored = done.send(child.wait());
    });
    if let Ok(status) = finished.recv_timeout(budget) {
        return status.map_err(|e| format!("wait: {e}"));
    }
    kill_group(id);
    let _ignored = finished.recv();
    Err(format!(
        "ran past its {} s budget; killed its whole process group (cbmc included). \
         Narrow the slowest harness or park it (docs/deeper-verification.md)",
        budget.as_secs()
    ))
}

/// Kills the process `id` and every process in its group (on Windows, its process tree).
fn kill_group(id: u32) {
    #[cfg(unix)]
    let _ignored = Command::new("kill")
        .args(["-KILL", "--", &format!("-{id}")])
        .status();
    #[cfg(windows)]
    let _ignored = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &id.to_string()])
        .status();
}

/// Fails when Kani's log shows a harness with a cover property it could not satisfy.
///
/// # Errors
///
/// Returns an error naming each such harness, or when the log can't be read.
fn check_log(log: &Path) -> Result<(), String> {
    let text = fs::read_to_string(log).map_err(|e| format!("read {}: {e}", log.display()))?;
    let uncovered = unsatisfied_covers(&text);
    if uncovered.is_empty() {
        say("kani: every cover property satisfied");
        Ok(())
    } else {
        Err(format!(
            "a cover property was not satisfied, so these harnesses may prove nothing: {}; \
             loosen the assumptions or fix the cover (docs/deeper-verification.md)",
            uncovered.join(", ")
        ))
    }
}

/// The harnesses in a Kani log whose `** N of M cover properties satisfied` line has `N < M`.
///
/// With `--jobs`, a line may be prefixed by its worker (`Thread 3: Checking harness x...`), and a
/// result block follows a bare `Thread 3: ` line, so the last worker seen names the harness an
/// unprefixed result line is for.
fn unsatisfied_covers(log: &str) -> Vec<String> {
    let mut running: Vec<(String, String)> = Vec::new();
    let mut current = String::new();
    let mut found = Vec::new();
    for line in log.lines() {
        let (worker, rest) = line
            .strip_prefix("Thread ")
            .and_then(|tail| tail.split_once(':'))
            .map_or(("", line), |(worker, rest)| (worker, rest.trim_start()));
        if let Some(name) = rest
            .strip_prefix("Checking harness ")
            .map(|name| name.trim_end_matches("...").trim())
        {
            running.retain(|(held, _)| held != worker);
            running.push((worker.to_owned(), name.to_owned()));
            name.clone_into(&mut current);
            continue;
        }
        if let Some((_, name)) = running.iter().find(|(held, _)| held == worker) {
            name.clone_into(&mut current);
        }
        if let Some(counts) = rest
            .trim()
            .strip_prefix("** ")
            .and_then(|counts| counts.strip_suffix(" cover properties satisfied"))
            && let Some((satisfied, total)) = counts.split_once(" of ")
            && satisfied != total
        {
            found.push(current.clone());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::{KANI_ARGS, LOG, Scope, kani_args, run, run_capped, run_with, unsatisfied_covers};

    /// Kani's log for two parallel harnesses, one whose cover can't be satisfied (Kani 0.68).
    const PARALLEL_LOG: &str = "\
Thread 11: Checking harness proofs::fine...
Thread 10: Checking harness proofs::vacuous...
Thread 10: \n\
VERIFICATION RESULT:
 ** 0 of 1 failed
 ** 0 of 1 cover properties satisfied
VERIFICATION:- SUCCESSFUL
Thread 11: \n\
VERIFICATION RESULT:
 ** 0 of 33 failed
 ** 1 of 1 cover properties satisfied
VERIFICATION:- SUCCESSFUL
";

    #[test]
    fn an_unsatisfied_cover_names_its_harness_even_with_parallel_workers() {
        assert_eq!(unsatisfied_covers(PARALLEL_LOG), ["proofs::vacuous"]);
        let serial = "Checking harness one...\n ** 2 of 2 cover properties satisfied\n\
                      Checking harness two...\n ** 1 of 2 cover properties satisfied\n";
        assert_eq!(unsatisfied_covers(serial), ["two"]);
        assert_eq!(
            unsatisfied_covers("Checking harness x...\n ** 0 of 3 failed\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn each_worker_keeps_its_own_harness_when_another_starts_one() {
        let log = "Thread 1: Checking harness a...\nThread 2: Checking harness b...\n\
                   Thread 1: \n ** 0 of 1 cover properties satisfied\n\
                   Thread 1: Checking harness c...\nThread 2: \n\
                   ** 1 of 2 cover properties satisfied\n\
                   Thread 1: ** 0 of 1 cover properties satisfied\n";
        assert_eq!(unsatisfied_covers(log), ["a", "b", "c"]);
    }

    #[test]
    fn ci_runs_kani_with_the_same_arguments() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        let ci = root.join(".github/workflows/ci.yml");
        // A prototype project has no CI: `cargo xtask kani` is the only way its proofs run.
        if crate::template_copies::is_prototype(root) {
            assert!(!ci.exists(), "a prototype project has no CI");
            return;
        }
        let workflow = fs::read_to_string(ci).expect("ci.yml");
        let job = workflow.split("\n  kani:\n").nth(1).expect("a kani job");
        let args = job.split("args: >-").nth(1).expect("the action's args");
        let args: Vec<&str> = args
            .lines()
            .skip(1)
            .take_while(|line| line.starts_with("            "))
            .flat_map(str::split_whitespace)
            .collect();
        assert_eq!(args, KANI_ARGS);
        assert!(
            job.contains("cargo xtask kani --covers target/kani/kani.log"),
            "{job}"
        );
    }

    #[test]
    fn slow_runs_get_the_longer_limit_and_a_harness_filter_is_passed() {
        let fast = kani_args(Scope::Job, None);
        assert_eq!(fast, KANI_ARGS);
        let slow = kani_args(Scope::WithParked, Some("proofs::big"));
        assert!(
            slow.windows(2)
                .any(|pair| pair == ["--harness-timeout", "30m"])
        );
        assert!(slow.ends_with(&["--harness".to_owned(), "proofs::big".to_owned()]));
    }

    #[test]
    fn unknown_or_incomplete_arguments_run_nothing() {
        let root = Path::new("/nonexistent");
        let error = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
            run(root, &args).expect_err("refused")
        };
        assert!(error(&["--fast"]).starts_with("unknown argument `--fast`"));
        assert_eq!(error(&["--harness"]), "--harness needs a name");
        assert!(error(&["--covers", "missing.log"]).starts_with("read "));
    }

    /// A scratch repository holding a stand-in for `cargo` that runs `body`; removed by the caller.
    #[cfg(unix)]
    fn fake_cargo(name: &str, body: &str) -> (std::path::PathBuf, String) {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("xtask-kani-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("target/kani")).expect("scratch repo");
        let script = root.join("fake-cargo");
        fs::write(&script, format!("#!/bin/sh\n{body}\n")).expect("write the stand-in");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("make it runnable");
        (root, script.display().to_string())
    }

    #[cfg(unix)]
    #[test]
    fn a_run_passes_the_flags_and_judges_the_fresh_log() {
        let satisfied = "printf 'Checking harness a...\\n ** 1 of 1 cover properties satisfied\\n'";
        let (root, cargo) = fake_cargo(
            "pass",
            &format!(
                "printf '%s' \"$RUSTFLAGS\" > rustflags; printf '%s ' \"$@\" > args; {satisfied} > {LOG}"
            ),
        );
        let args: Vec<String> = ["--slow", "--harness", "a"].map(str::to_owned).to_vec();
        let outcome = run_with(&root, &args, &cargo);
        let rustflags = fs::read_to_string(root.join("rustflags")).expect("the stand-in ran");
        let passed = fs::read_to_string(root.join("args")).expect("the stand-in ran");
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(outcome, Ok(()));
        assert_eq!(rustflags, "--cfg kani_slow");
        assert!(passed.starts_with("kani -p domain "), "{passed}");
        assert!(passed.contains("--harness-timeout 30m"), "{passed}");
        assert!(passed.ends_with("--harness a "), "{passed}");
    }

    #[cfg(unix)]
    #[test]
    fn a_run_fails_on_an_unsatisfied_cover_a_failed_kani_or_a_missing_log() {
        let unsatisfied =
            "printf 'Checking harness b...\\n ** 0 of 1 cover properties satisfied\\n'";
        let (root, cargo) = fake_cargo("covers", &format!("{unsatisfied} > {LOG}"));
        let covers = run_with(&root, &[], &cargo);
        let (failing, failing_cargo) = fake_cargo("failing", "exit 3");
        let failed = run_with(&failing, &[], &failing_cargo);
        let (stale, silent_cargo) = fake_cargo("stale", "exit 0");
        fs::write(stale.join(LOG), " ** 1 of 1 cover properties satisfied\n").expect("an old log");
        let silent = run_with(&stale, &[], &silent_cargo);
        for dir in [&root, &failing, &stale] {
            fs::remove_dir_all(dir).expect("remove scratch repo");
        }
        let covers = covers.expect_err("an unsatisfied cover fails");
        assert!(covers.contains("may prove nothing: b;"), "{covers}");
        let failed = failed.expect_err("a failing kani fails");
        assert!(failed.starts_with("cargo kani exited with"), "{failed}");
        let silent = silent.expect_err("an old log is never read");
        assert!(silent.starts_with("read "), "{silent}");
    }

    #[test]
    fn the_covers_flag_judges_a_given_log() {
        let dir = std::env::temp_dir().join(format!("xtask-kani-log-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch dir");
        fs::write(dir.join("bad.log"), PARALLEL_LOG).expect("write log");
        fs::write(
            dir.join("good.log"),
            " ** 2 of 2 cover properties satisfied\n",
        )
        .expect("write log");
        let covers = |log: &str| run(&dir, &["--covers".to_owned(), log.to_owned()]);
        let bad = covers("bad.log");
        let good = covers("good.log");
        fs::remove_dir_all(&dir).expect("remove scratch dir");
        assert!(bad.is_err_and(|e| e.contains("proofs::vacuous")));
        assert_eq!(good, Ok(()));
    }

    #[cfg(unix)]
    #[test]
    fn a_run_past_its_budget_loses_its_whole_process_group() {
        let dir = std::env::temp_dir().join(format!("xtask-kani-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch dir");
        let pid_file = dir.join("grandchild.pid");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!("sleep 30 & echo $! > {}; wait", pid_file.display()),
        ]);
        let started = Instant::now();
        let outcome = run_capped(&mut command, Duration::from_secs(1));
        let elapsed = started.elapsed();
        let grandchild = fs::read_to_string(&pid_file).expect("the grandchild started");
        fs::remove_dir_all(&dir).expect("remove scratch dir");
        let message = outcome.expect_err("over budget");
        assert!(
            message.contains("killed its whole process group"),
            "{message}"
        );
        assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
        // SIGKILL is delivered asynchronously, and a killed process stays a zombie until it is
        // reaped, so ask `ps` a bounded number of times for a process that is still running.
        let running = || {
            Command::new("ps")
                .args(["-o", "stat=", "-p", grandchild.trim()])
                .output()
                .is_ok_and(|out| {
                    let state = String::from_utf8_lossy(&out.stdout);
                    !state.trim().is_empty() && !state.trim().starts_with('Z')
                })
        };
        let alive = (0..500).all(|_| running());
        assert!(!alive, "the grandchild `sleep` outlived the budget");
    }

    #[test]
    fn a_run_inside_its_budget_returns_its_status() {
        let status = run_capped(
            Command::new("true").current_dir("/"),
            Duration::from_secs(10),
        );
        assert!(status.expect("ran").success());
    }
}
