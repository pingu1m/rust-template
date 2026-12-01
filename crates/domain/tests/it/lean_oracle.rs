//! Differential test against the Lean reference model (`verification/lean-model`).
//!
//! The Lean model is the spec made executable, with its laws proved in Lean. This test feeds the
//! same generated command sequences to the Rust core and to the compiled Lean oracle and requires
//! identical outcomes, line by line. It ties the Rust code to the proved model by testing, not by
//! proof (the Cedar pattern).
//!
//! Ignored by default because it needs the oracle built: `cd verification/lean-model && lake build`,
//! then `cargo nextest run -p domain --run-ignored only lean_oracle`. CI's `lean` job does both.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command as Process, Stdio};

use domain::{Account, Amount, Command, CommandId, CommandKind, decide, evolve};

use crate::contracts::describe;

/// How many sequences, and commands per sequence, to compare.
const SEQUENCES: usize = 2_000;
/// Commands per generated sequence.
const COMMANDS_PER_SEQUENCE: usize = 30;

/// A small deterministic generator, so every run compares the same inputs.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

/// Amounts that hit the interesting edges: zero, small, and near the top of `u64`.
fn amount(random: &mut Xorshift) -> Amount {
    Amount::new(match random.below(4) {
        0 => 0,
        1 => u64::MAX - random.below(3),
        _ => random.below(200),
    })
}

/// A command; ids come from a small range so retries and collisions are common.
fn command(random: &mut Xorshift) -> Command {
    let kind = match random.below(10) {
        0 => CommandKind::Open,
        1 => CommandKind::Close,
        2..=5 => CommandKind::Deposit(amount(random)),
        _ => CommandKind::Withdraw(amount(random)),
    };
    Command {
        id: CommandId::new(random.below(40)),
        kind,
    }
}

fn render(command: Command) -> String {
    let id = command.id.get();
    match command.kind {
        CommandKind::Open => format!("{id} open"),
        CommandKind::Deposit(amount) => format!("{id} deposit {amount}"),
        CommandKind::Withdraw(amount) => format!("{id} withdraw {amount}"),
        CommandKind::Close => format!("{id} close"),
    }
}

fn oracle_path() -> PathBuf {
    std::env::var_os("LEDGER_LEAN_ORACLE").map_or_else(
        || {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../verification/lean-model/.lake/build/bin/ledger-oracle")
        },
        PathBuf::from,
    )
}

#[test]
#[ignore = "needs the Lean oracle built; run by CI's lean job"]
fn rust_core_agrees_with_the_lean_model() {
    let mut random = Xorshift(0x9E37_79B9_7F4A_7C15);
    let mut input = String::new();
    let mut expected = Vec::new();
    for _ in 0..SEQUENCES {
        input.push_str("reset\n");
        let mut account = Account::default();
        for _ in 0..COMMANDS_PER_SEQUENCE {
            let command = command(&mut random);
            input.push_str(&render(command));
            input.push('\n');
            let result = decide(&account, command);
            expected.push(describe(&result));
            for event in result.iter().flatten() {
                account = evolve(account, event).expect("decide only emits replayable events");
            }
        }
    }
    let mut oracle = Process::new(oracle_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the Lean oracle is built (see this file's docs)");
    // Write from another thread: writing everything before reading would deadlock once both
    // pipe buffers fill.
    let mut stdin = oracle.stdin.take().expect("stdin is piped");
    let to_write = input.clone();
    let writer = std::thread::spawn(move || stdin.write_all(to_write.as_bytes()));
    let output = oracle.wait_with_output().expect("the oracle finishes");
    writer
        .join()
        .expect("the writer thread finishes")
        .expect("the oracle reads its input");
    let actual = String::from_utf8(output.stdout).expect("the oracle prints UTF-8");
    let actual: Vec<&str> = actual.lines().collect();
    assert_eq!(
        actual.len(),
        expected.len(),
        "the oracle answers every command"
    );
    let commands: Vec<&str> = input.lines().filter(|line| *line != "reset").collect();
    for (index, (rust, lean)) in expected.iter().zip(&actual).enumerate() {
        assert_eq!(
            rust, lean,
            "command {index} `{}`: Rust and Lean disagree",
            commands[index]
        );
    }
}
