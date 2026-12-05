//! Runs the human-owned acceptance scenarios in `contracts/ledger/*.scenario`.
//!
//! Agents may read the scenarios but must not change them; CI and CODEOWNERS route any change
//! there to a human. A failing scenario means the code changed behavior, not that the scenario is
//! wrong.

use std::fs;
use std::path::{Path, PathBuf};

use domain::{Account, Amount, Command, CommandId, CommandKind, decide, describe, evolve};

fn contracts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/ledger")
}

/// Parses `<id> <open|deposit N|withdraw N|close>`.
fn parse_command(text: &str) -> Command {
    let words: Vec<&str> = text.split_whitespace().collect();
    let id = CommandId::new(words[0].parse().expect("command id is a number"));
    let amount = || Amount::new(words[2].parse().expect("amount is a number"));
    let kind = match words[1] {
        "open" => CommandKind::Open,
        "deposit" => CommandKind::Deposit(amount()),
        "withdraw" => CommandKind::Withdraw(amount()),
        "close" => CommandKind::Close,
        other => panic!("unknown command `{other}`"),
    };
    Command { id, kind }
}

/// One `<command> => <expected outcome>` line of a scenario file.
pub(crate) struct ScenarioLine<'text> {
    /// The 1-based line number in the file.
    pub(crate) number: usize,
    pub(crate) command: &'text str,
    pub(crate) expected: &'text str,
}

/// Every `contracts/ledger/*.scenario` file, sorted.
pub(crate) fn scenario_files() -> Vec<PathBuf> {
    let mut scenarios: Vec<PathBuf> = fs::read_dir(contracts_dir())
        .expect("contracts/ledger exists")
        .map(|entry| entry.expect("directory entry is readable").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scenario"))
        .collect();
    scenarios.sort();
    assert!(!scenarios.is_empty(), "at least one scenario must exist");
    scenarios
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

fn check_scenario(path: &Path) {
    let text = fs::read_to_string(path).expect("scenario file is readable");
    let mut account = Account::default();
    for line in scenario_lines(&text) {
        let result = decide(&account, parse_command(line.command));
        assert_eq!(
            describe(&result),
            line.expected,
            "{}:{}: `{} => {}`",
            path.display(),
            line.number,
            line.command,
            line.expected
        );
        for event in result.iter().flatten() {
            account = evolve(account, event).expect("decide only emits replayable events");
        }
    }
}

#[test]
fn every_ledger_scenario_holds() {
    for scenario in &scenario_files() {
        check_scenario(scenario);
    }
}
