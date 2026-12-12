//! `cargo xtask`: the project's own tooling.
//!
//! - `cargo xtask ci` runs every gate in order and stops at the first failure. It must pass before
//!   anyone says "done". `cargo xtask ci --keep-going` runs every gate and names every failure.
//! - `cargo xtask evidence` runs every gate without stopping and writes
//!   `target/evidence/evidence.json`, the machine-readable record a merge bot checks.
//! - `cargo xtask fast` runs clippy, the tests and `cargo shear`: what the Stop hook and the pre-push
//!   git hook run.
//! - `cargo xtask hooks` installs the git hooks in `.pre-commit-config.yaml` with prek.
//! - `cargo xtask kani` proves the core with CI's Kani flags under a time budget, killing the whole
//!   process group when it runs out, and fails on a cover property Kani could not satisfy.
//! - `cargo xtask evidence-bundle name=result ...` merges every required CI job's result with the
//!   gate evidence into `target/evidence/bundle.json`.
//! - `cargo xtask layers`, `tidy`, `spec-evidence`, `spec-ears` and `plan-tier` run one check.
//! - `cargo xtask skill-eval [WORKSPACE]` grades a workspace against the `decider-core` skill eval.

mod agent_config;
mod agent_settings;
mod agent_skills;
mod append_only;
mod bundle;
mod claude_hooks;
mod contract_locks;
mod evidence;
mod gates;
mod git_hooks;
mod hidden_chars;
mod kani;
mod layers;
mod plan_tier;
mod rename;
mod skill_eval;
mod spec_ears;
mod spec_evidence;
mod template_copies;
mod tidy;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The `ci` flag that runs every gate instead of stopping at the first failure.
const KEEP_GOING: &str = "--keep-going";

/// The usage text printed by `cargo xtask --help` and for an unknown command.
const HELP: &str = "\
usage: cargo xtask <command>

commands:
  ci [--keep-going]
                 run every gate, stop at the first failure (--keep-going: run them all
                 and name every failed gate)
  fast           run clippy, the tests and cargo shear (the Stop hook and pre-push run this)
  evidence       run every gate, write target/evidence/evidence.json
  evidence-bundle NAME=RESULT...
                 merge CI job results and the gate evidence into target/evidence/bundle.json
  hooks          install the git hooks in .pre-commit-config.yaml (prek install); people
                 run it once per clone, agents never do
  kani [--slow] [--harness NAME]
                 prove the core with CI's Kani flags in its own process group under a time
                 budget (the whole group is killed when it runs out) and fail on an
                 unsatisfied cover; --slow also proves the harnesses parked behind
                 --cfg kani_slow
  kani --covers LOG
                 fail on an unsatisfied cover in a Kani log (CI's kani job)
  layers         check crate dependencies against xtask/layers.toml
  skill-eval [WORKSPACE]
                 check the decider-core eval cases and grade WORKSPACE (default: this repository)
  spec-evidence  check every row of a spec's evidence table names evidence that exists
                 (missing evidence of a draft spec or a `pending:` row is pending)
  spec-ears      check every requirement row (R<n>) in specs/ is one EARS sentence with one
                 SHALL and no weak word; at most three open questions, none once approved
  plan-tier      check every `Tier: cheap` plan has Facts, Allowed files, Forbidden,
                 Stop conditions and a Completion report, and a Test first line and a Done
                 when line with a type check in each step
  rename NAME    rename the example domain (ledger) to NAME everywhere; see
                 docs/repository-setup.md
  tidy           check file size, lint-exception reasons, to-do markers, constant docs,
                 history and commented-out comments, required lines, doc and plan paths,
                 the length of AGENTS.md, invisible characters in every text file, agent
                 hook and editor task allow-lists, git hook entries and pins, and
                 append-only corpus and migration files, Copier template copies, and
                 contract copies against their locks
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = arguments.first().cloned().unwrap_or_default();
    let rest = arguments.get(1..).unwrap_or_default();
    let Some(outcome) = run(&command, rest, &workspace_root()) else {
        let _ignored = write!(io::stdout(), "{HELP}");
        return if command.is_empty() || command == "--help" {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ignored = writeln!(io::stderr(), "xtask {command}: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs one command against the repository at `root`, or returns `None` for an unknown command.
fn run(command: &str, rest: &[String], root: &Path) -> Option<Result<(), String>> {
    let outcome = match command {
        "ci" => match rest {
            [] => gates::verdict(&gates::run_all(root, gates::Mode::StopAtFirstFailure)),
            [flag] if flag == KEEP_GOING => {
                gates::verdict(&gates::run_all(root, gates::Mode::RunEverything))
            }
            _ => Err(format!(
                "unknown arguments {rest:?}; the only one is {KEEP_GOING}"
            )),
        },
        "fast" => gates::verdict(&gates::run_fast(root)),
        "hooks" => git_hooks::install(root, git_hooks::PREK),
        "kani" => kani::run(root, rest),
        "rename" => rename::run(root, rest),
        "evidence" => evidence::write(root),
        "evidence-bundle" => bundle::write(root, rest),
        "skill-eval" => {
            let workspace = rest
                .first()
                .map_or_else(|| root.to_path_buf(), PathBuf::from);
            skill_eval::grade(root, &workspace)
        }
        "layers" => layers::check(root),
        "tidy" => tidy::check(root),
        "spec-evidence" => spec_evidence::check(root),
        "spec-ears" => spec_ears::check(root),
        "plan-tier" => plan_tier::check(root),
        _ => return None,
    };
    Some(outcome)
}

/// The workspace root: the parent of this crate's manifest directory.
fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
}

/// Prints one progress line to stdout; progress output that fails to print is not an error.
fn say(line: &str) {
    let _ignored = writeln!(io::stdout(), "{line}");
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::run;

    /// An empty folder outside any Cargo workspace, where every gate fails fast.
    fn empty_repo(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-run-{name}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create scratch repo");
        root
    }

    #[test]
    fn ci_stops_at_the_first_failing_gate() {
        let root = empty_repo("ci");
        let outcome = run("ci", &[], &root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(outcome, Some(Err("failed gates: fmt".to_owned())));
    }

    #[test]
    fn ci_keep_going_runs_every_gate_and_names_each_failure() {
        let root = empty_repo("keep-going");
        let outcome = run("ci", &["--keep-going".to_owned()], &root);
        let unknown = run("ci", &["--sometimes".to_owned()], &root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let message = outcome
            .expect("a known command")
            .expect_err("every gate fails");
        assert!(
            message.starts_with("failed gates: fmt, clippy, test,"),
            "{message}"
        );
        assert!(message.ends_with("skill-eval"), "{message}");
        assert!(
            !root.join("target/evidence/evidence.json").exists(),
            "--keep-going writes no evidence"
        );
        let unknown = unknown.expect("a known command").expect_err("unknown flag");
        assert!(unknown.starts_with("unknown arguments"), "{unknown}");
    }

    #[test]
    fn evidence_runs_every_gate_and_writes_the_record() {
        let root = empty_repo("evidence");
        let outcome = run("evidence", &[], &root);
        let record = fs::read_to_string(root.join("target/evidence/evidence.json"));
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let message = outcome
            .expect("a known command")
            .expect_err("every gate fails");
        assert!(
            message.starts_with("failed gates: fmt, clippy, test,"),
            "{message}"
        );
        let record = record.expect("the evidence file is written");
        assert!(record.contains("\"name\": \"skill-eval\""), "{record}");
        assert!(
            record.trim_end().ends_with("\"result\": \"failed\"\n}"),
            "{record}"
        );
    }

    #[test]
    fn each_check_command_runs_its_own_check() {
        let root = empty_repo("checks");
        let layers = run("layers", &[], &root);
        let tidy = run("tidy", &[], &root);
        let spec_evidence = run("spec-evidence", &[], &root);
        let spec_ears = run("spec-ears", &[], &root);
        let plan_tier = run("plan-tier", &[], &root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        let error = |outcome: Option<Result<(), String>>| {
            outcome
                .expect("a known command")
                .expect_err("an empty repo fails")
        };
        assert!(error(layers).starts_with("read layers.toml:"));
        assert!(error(tidy).starts_with("read "));
        assert!(error(spec_evidence).starts_with("read "));
        assert!(error(spec_ears).starts_with("read "));
        assert!(error(plan_tier).starts_with("read "));
    }

    #[test]
    fn fast_and_hooks_are_commands() {
        let root = empty_repo("fast-hooks");
        let fast = run("fast", &[], &root);
        let hooks = run("hooks", &[], &root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(fast, Some(Err("failed gates: clippy".to_owned())));
        assert!(
            hooks.is_some_and(|outcome| outcome.is_err()),
            "no git repo to install into"
        );
    }

    #[test]
    fn kani_is_a_command() {
        let outcome = run(
            "kani",
            &["--covers".to_owned(), "no-such.log".to_owned()],
            Path::new("/nonexistent"),
        );
        assert!(
            outcome.is_some_and(|result| result.is_err_and(|e| e.starts_with("read "))),
            "the kani command reads the log it is given"
        );
    }

    #[test]
    fn rename_is_a_command_that_needs_a_name() {
        let outcome = run("rename", &[], Path::new("/nonexistent"));
        assert_eq!(
            outcome,
            Some(Err("usage: cargo xtask rename NAME".to_owned()))
        );
    }

    #[test]
    fn an_unknown_command_runs_nothing() {
        assert_eq!(run("no-such-command", &[], Path::new("/nonexistent")), None);
    }
}
