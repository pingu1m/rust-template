//! `cargo xtask`: the project's own tooling.
//!
//! - `cargo xtask ci` runs every gate in order and stops at the first failure. It must pass before
//!   anyone says "done".
//! - `cargo xtask evidence` runs every gate without stopping and writes
//!   `target/evidence/evidence.json`, the machine-readable record a merge bot checks.
//! - `cargo xtask evidence-bundle name=result ...` merges every required CI job's result with the
//!   gate evidence into `target/evidence/bundle.json`.
//! - `cargo xtask layers` and `cargo xtask tidy` run the two structural checks on their own.
//! - `cargo xtask skill-eval [WORKSPACE]` grades a workspace against the `decider-core` skill eval.

mod agent_settings;
mod append_only;
mod bundle;
mod evidence;
mod gates;
mod hidden_chars;
mod layers;
mod skill_eval;
mod spec_evidence;
mod template_copies;
mod tidy;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The usage text printed by `cargo xtask --help` and for an unknown command.
const HELP: &str = "\
usage: cargo xtask <command>

commands:
  ci             run every gate, stop at the first failure
  evidence       run every gate, write target/evidence/evidence.json
  evidence-bundle NAME=RESULT...
                 merge CI job results and the gate evidence into target/evidence/bundle.json
  layers         check crate dependencies against xtask/layers.toml
  skill-eval [WORKSPACE]
                 check the decider-core eval cases and grade WORKSPACE (default: this repository)
  spec-evidence  check every invariant in specs/ names evidence that exists
  tidy           check file size, lint-exception reasons, to-do markers, constant docs,
                 history and commented-out comments, required lines, doc and plan paths,
                 the length of AGENTS.md, invisible characters in every text file, and
                 append-only corpus and migration files, and Copier template copies
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = arguments.first().cloned().unwrap_or_default();
    let rest = arguments.get(1..).unwrap_or_default();
    let root = workspace_root();
    let outcome = match command.as_str() {
        "ci" => gates::verdict(&gates::run_all(&root, gates::Mode::StopAtFirstFailure)),
        "evidence" => evidence::write(&root),
        "evidence-bundle" => bundle::write(&root, rest),
        "skill-eval" => {
            let workspace = rest.first().map_or_else(|| root.clone(), PathBuf::from);
            skill_eval::grade(&root, &workspace)
        }
        "layers" => layers::check(&root),
        "tidy" => tidy::check(&root),
        "spec-evidence" => spec_evidence::check(&root),
        _ => {
            let _ignored = write!(io::stdout(), "{HELP}");
            return if command.is_empty() || command == "--help" {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ignored = writeln!(io::stderr(), "xtask {command}: {message}");
            ExitCode::FAILURE
        }
    }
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
