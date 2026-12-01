//! `ledger`: reads one command per line on stdin and prints each outcome on stdout.
//!
//! Input lines look like `1 open`, `2 deposit 100`, `3 withdraw 30`, `4 close`. The program keeps
//! the history in memory; it exists to show a thin binary on top of the `app` shell.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use app::{InMemoryStore, handle};
use domain::{Amount, Command, CommandId, CommandKind};

fn main() -> ExitCode {
    match run(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Writing to stderr can itself fail; there is nowhere left to report that.
            let _ignored = writeln!(io::stderr(), "ledger: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut store = InMemoryStore::default();
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        match parse_command(&line) {
            Ok(command) => match handle(&mut store, command) {
                Ok(events) => writeln!(output, "{line} => {events:?}")?,
                Err(error) => writeln!(output, "{line} => {error}")?,
            },
            Err(reason) => writeln!(output, "{line} => invalid input: {reason}")?,
        }
    }
    Ok(())
}

/// Parses `<id> <open | deposit N | withdraw N | close>`.
fn parse_command(line: &str) -> Result<Command, &'static str> {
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

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn prints_one_outcome_per_line() {
        let input = "1 open\n2 deposit 5\n3 withdraw 9\n";
        let mut output = Vec::new();
        run(input.as_bytes(), &mut output).expect("run succeeds");
        let text = String::from_utf8(output).expect("output is UTF-8");
        assert_eq!(text.lines().count(), 3);
        assert!(
            text.lines()
                .nth(2)
                .is_some_and(|line| line.contains("insufficient funds"))
        );
    }
}
