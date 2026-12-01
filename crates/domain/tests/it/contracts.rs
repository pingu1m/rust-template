//! Runs the human-owned acceptance scenarios in `contracts/ledger/*.scenario`.
//!
//! Agents may read the scenarios but must not change them; CI and CODEOWNERS route any change
//! there to a human. A failing scenario means the code changed behavior, not that the scenario is
//! wrong.

use std::fs;
use std::path::{Path, PathBuf};

use domain::{Account, Amount, Command, CommandId, CommandKind, Event, decide, evolve};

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

/// Describes an outcome the way the scenario files spell it.
pub(crate) fn describe(result: &Result<Vec<Event>, domain::DomainError>) -> String {
    match result {
        Err(error) => format!("error {}", error.code()),
        Ok(events) if events.is_empty() => "no-op".to_owned(),
        Ok(events) => events
            .iter()
            .map(|event| match *event {
                Event::Opened { .. } => "opened".to_owned(),
                Event::Deposited { amount, .. } => format!("deposited {amount}"),
                Event::Withdrew { amount, .. } => format!("withdrew {amount}"),
                Event::Closed { .. } => "closed".to_owned(),
            })
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn check_scenario(path: &Path) {
    let text = fs::read_to_string(path).expect("scenario file is readable");
    let mut account = Account::default();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (command, expected) = line.split_once("=>").expect("line has `=>`");
        let result = decide(&account, parse_command(command));
        assert_eq!(
            describe(&result),
            expected.trim(),
            "{}:{}: `{line}`",
            path.display(),
            number + 1
        );
        for event in result.iter().flatten() {
            account = evolve(account, event).expect("decide only emits replayable events");
        }
    }
}

#[test]
fn every_ledger_scenario_holds() {
    let mut scenarios: Vec<PathBuf> = fs::read_dir(contracts_dir())
        .expect("contracts/ledger exists")
        .map(|entry| entry.expect("directory entry is readable").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scenario"))
        .collect();
    scenarios.sort();
    assert!(!scenarios.is_empty(), "at least one scenario must exist");
    for scenario in &scenarios {
        check_scenario(scenario);
    }
}
