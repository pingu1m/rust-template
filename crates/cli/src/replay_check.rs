//! `ledger replay-check PATH...`: re-checks the spec's invariants on recorded histories.
//!
//! A path is a scenario file (`contracts/ledger/*.scenario`), a corpus file
//! (`contracts/events/ledger/v1/*.json`) or a folder of either. Each history is folded through
//! `evolve` from the initial state and checked with `domain::invariants::violated_invariants`.
//! One [`Report`] per stream; the run fails when any stream breaks an invariant or can't be read.
//! The gate runs it on the contract scenarios and the golden corpus; `ledger-http replay-check
//! --database-url URL` runs the same check on every stream in a Postgres store
//! (`docs/operations.md`).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use app::corpus::read_corpus_stream;
use app::{InMemoryStore, handle};
use domain::Event;
use domain::invariants::violated_invariants;

use crate::parse_command;

/// The corpus file that holds expected states, not a stream; skipped when reading a folder.
const EXPECTED_STATE: &str = "expected-state.json";

/// One stream's name and the problems found in it (none when it passes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The file, and the stream id when the file names one.
    pub name: String,
    /// Broken invariant ids and unreadable events; empty when the stream passes.
    pub problems: Vec<String>,
}

impl Report {
    /// A report for `name` with the given problems.
    #[must_use]
    pub fn new(name: impl Into<String>, problems: Vec<String>) -> Self {
        Self {
            name: name.into(),
            problems,
        }
    }

    /// The invariants broken by `log`, as a report for `name`.
    #[must_use]
    pub fn of_log(name: impl Into<String>, log: &[Event]) -> Self {
        let broken = violated_invariants(log, None);
        Self::new(name, broken.into_iter().map(str::to_owned).collect())
    }
}

/// Checks a scenario file, a corpus file, or every such file in a folder.
#[must_use]
pub fn file_reports(path: &Path) -> Vec<Report> {
    if path.is_dir() {
        let mut children: Vec<_> = fs::read_dir(path)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|child| {
                let wanted = child
                    .extension()
                    .is_some_and(|ext| ext == "json" || ext == "scenario");
                wanted && child.file_name().is_some_and(|name| name != EXPECTED_STATE)
            })
            .collect();
        children.sort();
        return children.iter().map(|child| file_report(child)).collect();
    }
    vec![file_report(path)]
}

fn file_report(path: &Path) -> Report {
    let shown = path.display().to_string();
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Report::new(shown, vec![format!("unreadable file: {error}")]),
    };
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("scenario") => match scenario_events(&text) {
            Ok(log) => Report::of_log(shown, &log),
            Err(problem) => Report::new(shown, vec![problem]),
        },
        Some("json") => corpus_report(&shown, &text),
        _ => Report::new(
            shown,
            vec!["not a .scenario or .json file, or a folder of them".to_owned()],
        ),
    }
}

fn corpus_report(shown: &str, text: &str) -> Report {
    let stream = match read_corpus_stream(text) {
        Ok(stream) => stream,
        Err(problem) => return Report::new(shown, vec![format!("not a corpus stream: {problem}")]),
    };
    let name = format!("{shown} ({})", stream.stream_id);
    let (events, unreadable): (Vec<_>, Vec<_>) = stream.events.into_iter().partition(Result::is_ok);
    if !unreadable.is_empty() {
        let problems = unreadable
            .into_iter()
            .filter_map(Result::err)
            .map(|error| error.to_string());
        return Report::new(name, problems.collect());
    }
    let log: Vec<Event> = events.into_iter().filter_map(Result::ok).collect();
    Report::of_log(name, &log)
}

/// Runs a scenario's commands through the shell on an in-memory store; returns what it stored.
///
/// # Errors
///
/// Returns the first line that is not `<command> => <outcome>` with a valid command.
pub fn scenario_events(text: &str) -> Result<Vec<Event>, String> {
    let mut store = InMemoryStore::default();
    let mut log = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let number = index.saturating_add(1);
        let (command, _expected) = line
            .split_once("=>")
            .ok_or_else(|| format!("line {number}: expected `<command> => <outcome>`"))?;
        let command =
            parse_command(command).map_err(|reason| format!("line {number}: {reason}"))?;
        if let Ok(events) = handle(&mut store, command) {
            log.extend(events);
        }
    }
    Ok(log)
}

/// One line per report and whether every stream passed; no reports is a failure.
#[must_use]
pub fn render(reports: &[Report]) -> (String, bool) {
    let mut text = String::new();
    for report in reports {
        let verdict = if report.problems.is_empty() {
            "ok".to_owned()
        } else {
            format!("FAILED {}", report.problems.join(", "))
        };
        let _infallible = writeln!(text, "{}: {verdict}", report.name);
    }
    let passed = !reports.is_empty() && reports.iter().all(|report| report.problems.is_empty());
    (text, passed)
}

#[cfg(test)]
mod tests {
    use super::{Report, render, scenario_events};

    #[test]
    fn a_scenario_records_only_accepted_commands() {
        let log = scenario_events("1 open => opened\n2 withdraw 5 => error insufficient-funds\n")
            .expect("a valid scenario");
        assert_eq!(log.len(), 1);
    }

    #[test]
    fn a_failing_or_empty_run_fails() {
        let failing = [Report::new("a", vec!["conservation".to_owned()])];
        assert_eq!(
            render(&failing),
            ("a: FAILED conservation\n".to_owned(), false)
        );
        assert!(!render(&[]).1);
        assert!(render(&[Report::new("b", vec![])]).1);
    }
}
