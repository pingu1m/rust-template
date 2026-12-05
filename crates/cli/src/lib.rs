//! The `ledger` program's input format: parsing and rendering one command per line.
//!
//! Lines look like `1 open`, `2 deposit 100`, `3 withdraw 30`, `4 close`. The parser handles
//! untrusted input, so it is fuzzed (`fuzz/fuzz_targets/parse_command.rs`): it must never panic,
//! and rendering a parsed command and parsing it again must give the same command.
//!
//! [`replay_check`] is the `ledger replay-check` subcommand: the spec's invariants, re-checked on
//! recorded histories.

pub mod replay_check;

use domain::{Amount, Command, CommandId, CommandKind};

/// Parses `<id> <open | deposit N | withdraw N | close>`.
///
/// # Errors
///
/// Returns a short reason when the line is not a valid command.
pub fn parse_command(line: &str) -> Result<Command, &'static str> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [id, verb, rest @ ..] = words.as_slice() else {
        return Err("expected `<id> <command>`");
    };
    let id = CommandId::new(id.parse().map_err(|_parse| "command id must be a number")?);
    let amount = || -> Result<Amount, &'static str> {
        let [text] = rest else {
            return Err("expected exactly one amount");
        };
        text.parse()
            .map(Amount::new)
            .map_err(|_parse| "amount must be a number")
    };
    let kind = match *verb {
        "open" => CommandKind::Open,
        "deposit" => CommandKind::Deposit(amount()?),
        "withdraw" => CommandKind::Withdraw(amount()?),
        "close" => CommandKind::Close,
        _ => return Err("expected open, deposit, withdraw or close"),
    };
    Ok(Command { id, kind })
}

/// Renders a command in the input format, so that `parse_command(&render_command(c)) == Ok(c)`.
#[must_use]
pub fn render_command(command: Command) -> String {
    let id = command.id.get();
    match command.kind {
        CommandKind::Open => format!("{id} open"),
        CommandKind::Deposit(amount) => format!("{id} deposit {amount}"),
        CommandKind::Withdraw(amount) => format!("{id} withdraw {amount}"),
        CommandKind::Close => format!("{id} close"),
    }
}

#[cfg(test)]
mod tests {
    use domain::{Amount, CommandKind};

    use super::{parse_command, render_command};

    #[test]
    fn every_command_kind_parses_and_renders_back() {
        let lines = ["1 open", "2 deposit 50", "3 withdraw 30", "4 close"];
        let kinds = [
            CommandKind::Open,
            CommandKind::Deposit(Amount::new(50)),
            CommandKind::Withdraw(Amount::new(30)),
            CommandKind::Close,
        ];
        for (line, kind) in lines.into_iter().zip(kinds) {
            let command = parse_command(line).expect("valid line");
            assert_eq!(command.kind, kind);
            assert_eq!(render_command(command), line);
        }
    }

    #[test]
    fn an_amount_on_open_is_ignored_but_a_missing_one_on_deposit_is_an_error() {
        assert!(parse_command("1 open 5").is_ok());
        assert!(parse_command("1 deposit").is_err());
    }
}
