//! Runs the human-owned acceptance scenarios in `contracts/ledger/*.scenario`.
//!
//! Agents may read the scenarios but must not change them; CI and CODEOWNERS route any change
//! there to a human. A failing scenario means the code changed behavior, not that the scenario is
//! wrong.
//!
//! A `*.scenario.pending` file is a scenario of the spec's next version, merged by a spec PR before
//! its implementation (docs/spec-governance.md#changing-an-approved-spec). It must not hold yet:
//! once the core satisfies it, the implementation PR renames it to `.scenario`.

use std::fs;
use std::path::{Path, PathBuf};

use domain::{Account, Amount, Command, CommandId, CommandKind, decide, describe, evolve};

fn contracts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/ledger")
}

/// Parses `<id> <open|deposit N|withdraw N|close>`. A verb the core doesn't know is an error, not
/// a panic: a spec PR's `.scenario.pending` file may use a command its implementation PR adds.
fn parse_command(text: &str) -> Result<Command, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let id = CommandId::new(words[0].parse().expect("command id is a number"));
    let amount = || {
        words
            .get(2)
            .map(|word| Amount::new(word.parse().expect("amount is a number")))
            .ok_or_else(|| format!("`{text}` has no amount"))
    };
    let kind = match words[1] {
        "open" => CommandKind::Open,
        "deposit" => CommandKind::Deposit(amount()?),
        "withdraw" => CommandKind::Withdraw(amount()?),
        "close" => CommandKind::Close,
        other => return Err(format!("unknown command `{other}`")),
    };
    Ok(Command { id, kind })
}

/// One `<command> => <expected outcome>` line of a scenario file.
pub(crate) struct ScenarioLine<'text> {
    /// The 1-based line number in the file.
    pub(crate) number: usize,
    pub(crate) command: &'text str,
    pub(crate) expected: &'text str,
}

/// Every `contracts/ledger/*<suffix>` file, sorted.
fn files_ending_with(suffix: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(contracts_dir())
        .expect("contracts/ledger exists")
        .map(|entry| entry.expect("directory entry is readable").path())
        .filter(|path| path.to_string_lossy().ends_with(suffix))
        .collect();
    files.sort();
    files
}

/// Every `contracts/ledger/*.scenario` file, sorted.
pub(crate) fn scenario_files() -> Vec<PathBuf> {
    let scenarios = files_ending_with(".scenario");
    assert!(!scenarios.is_empty(), "at least one scenario must exist");
    scenarios
}

/// Every `contracts/ledger/*.scenario.pending` file: the spec's next version, not yet true.
fn pending_scenario_files() -> Vec<PathBuf> {
    files_ending_with(".scenario.pending")
}

/// The command lines of a scenario, skipping blanks and `#` comments.
pub(crate) fn scenario_lines(text: &str) -> Vec<ScenarioLine<'_>> {
    text.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(number, line)| {
            let (command, expected) = line.split_once("=>").expect("line has `=>`");
            ScenarioLine {
                number,
                command: command.trim(),
                expected: expected.trim(),
            }
        })
        .collect()
}

/// Where the core first disagrees with a scenario, or `None` when it holds throughout.
fn scenario_problem(text: &str) -> Option<String> {
    let mut account = Account::default();
    for line in scenario_lines(text) {
        let command = match parse_command(line.command) {
            Ok(command) => command,
            Err(problem) => return Some(format!("line {}: {problem}", line.number)),
        };
        let result = decide(&account, command);
        let outcome = describe(&result);
        if outcome != line.expected {
            return Some(format!(
                "line {}: `{}` gave `{outcome}`, expected `{}`",
                line.number, line.command, line.expected
            ));
        }
        for event in result.iter().flatten() {
            account = evolve(account, event).expect("decide only emits replayable events");
        }
    }
    None
}

#[test]
fn every_scenario_holds() {
    for path in &scenario_files() {
        let text = fs::read_to_string(path).expect("scenario file is readable");
        assert_eq!(scenario_problem(&text), None, "{}", path.display());
    }
}

#[test]
fn no_pending_scenario_holds_yet() {
    let holding: Vec<PathBuf> = pending_scenario_files()
        .into_iter()
        .filter(|path| scenario_problem(&fs::read_to_string(path).expect("readable")).is_none())
        .collect();
    assert!(
        holding.is_empty(),
        "the core satisfies these; rename each to `.scenario`: {holding:?}"
    );
}

#[test]
fn a_scenario_the_core_breaks_is_reported_at_its_line() {
    assert_eq!(
        scenario_problem("1 open => opened\n2 open => opened\n").as_deref(),
        Some("line 2: `2 open` gave `error already-open`, expected `opened`")
    );
    assert_eq!(scenario_problem("1 open => opened\n"), None);
}

#[test]
fn a_command_the_core_does_not_know_yet_does_not_hold() {
    assert_eq!(
        scenario_problem("1 open => opened\n2 freeze => frozen\n").as_deref(),
        Some("line 2: unknown command `freeze`")
    );
    assert_eq!(
        scenario_problem("1 deposit => deposited 1\n").as_deref(),
        Some("line 1: `1 deposit` has no amount")
    );
}
