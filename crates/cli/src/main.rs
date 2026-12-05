//! `ledger`: reads one command per line on stdin and prints each outcome on stdout.
//!
//! Input lines look like `1 open`, `2 deposit 100`, `3 withdraw 30`, `4 close`. The program keeps
//! the history in memory; it exists to show a thin binary on top of the `app` shell.
//!
//! `ledger replay-check PATH...` re-checks the spec's invariants on scenario and corpus files
//! instead (see `cli::replay_check`).

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use app::{InMemoryStore, handle};
use cli::parse_command;
use cli::replay_check::{file_reports, render};

/// The usage line printed when `replay-check` gets no paths.
const REPLAY_CHECK_USAGE: &str =
    "usage: ledger replay-check PATH... (scenario files, corpus files or folders)";

/// The exit code for a command line the program does not understand, as `sysexits.h` has it.
const USAGE_ERROR: u8 = 64;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Some(("replay-check", paths)) = arguments
        .split_first()
        .map(|(first, rest)| (first.as_str(), rest))
    {
        return replay_check(paths);
    }
    match run(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Writing to stderr can itself fail; there is nowhere left to report that.
            let _ignored = writeln!(io::stderr(), "ledger: {error}");
            ExitCode::FAILURE
        }
    }
}

fn replay_check(paths: &[String]) -> ExitCode {
    if paths.is_empty() {
        let _ignored = writeln!(io::stderr(), "{REPLAY_CHECK_USAGE}");
        return ExitCode::from(USAGE_ERROR);
    }
    let reports: Vec<_> = paths
        .iter()
        .flat_map(|path| file_reports(Path::new(path)))
        .collect();
    let (text, passed) = render(&reports);
    // Output that fails to print still leaves the exit code to tell the verdict.
    let _ignored = write!(io::stdout(), "{text}");
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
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
