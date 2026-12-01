//! Property tests: the invariants in `specs/ledger.md`, checked over generated command histories.
//!
//! These are sampled evidence, not proofs; the Kani harnesses in `src/proofs.rs` prove the
//! per-command obligations for all inputs.

use domain::{Account, Amount, Command, CommandId, CommandKind, Event, decide, evolve, replay};
use proptest::prelude::*;

fn command_kind() -> impl Strategy<Value = CommandKind> {
    prop_oneof![
        1 => Just(CommandKind::Open),
        4 => (0_u64..1_000).prop_map(|n| CommandKind::Deposit(Amount::new(n))),
        4 => (0_u64..1_000).prop_map(|n| CommandKind::Withdraw(Amount::new(n))),
        1 => Just(CommandKind::Close),
    ]
}

fn commands() -> impl Strategy<Value = Vec<Command>> {
    prop::collection::vec(command_kind(), 0..60).prop_map(|kinds| {
        kinds
            .into_iter()
            .zip(1_u64..)
            .map(|(kind, id)| Command {
                id: CommandId::new(id),
                kind,
            })
            .collect()
    })
}

/// Runs every command through `decide` and `evolve`, returning the final state and the log.
fn run(commands: &[Command]) -> (Account, Vec<Event>) {
    let mut account = Account::Unopened;
    let mut log = Vec::new();
    for command in commands {
        if let Ok(events) = decide(&account, *command) {
            for event in &events {
                account = evolve(account, event).expect("decide only emits replayable events");
            }
            log.extend(events);
        }
    }
    (account, log)
}

proptest! {
    /// `replay-matches`: folding the stored log gives the same state as the live run.
    #[test]
    fn replaying_the_log_reproduces_the_state(commands in commands()) {
        let (account, log) = run(&commands);
        prop_assert_eq!(replay(&log), Ok(account));
    }

    /// `conservation`: the balance equals accepted deposits minus accepted withdrawals.
    #[test]
    fn balance_is_deposits_minus_withdrawals(commands in commands()) {
        let (account, log) = run(&commands);
        let mut deposited: u128 = 0;
        let mut withdrawn: u128 = 0;
        for event in &log {
            match *event {
                Event::Deposited { amount, .. } => deposited += u128::from(amount.minor_units()),
                Event::Withdrew { amount, .. } => withdrawn += u128::from(amount.minor_units()),
                Event::Opened { .. } | Event::Closed { .. } => {}
            }
        }
        prop_assert!(withdrawn <= deposited);
        prop_assert_eq!(u128::from(account.balance().minor_units()), deposited - withdrawn);
    }

    /// `idempotent-retry`: sending the same commands again changes nothing.
    #[test]
    fn retrying_every_command_is_a_no_op(commands in commands()) {
        let (account, _) = run(&commands);
        for command in &commands {
            let retried = decide(&account, *command);
            prop_assert!(matches!(retried, Ok(ref events) if events.is_empty()) || retried.is_err());
        }
    }

    /// `closed-is-final`: after `Closed`, no further event is ever recorded.
    #[test]
    fn nothing_follows_a_close(commands in commands()) {
        let (_, log) = run(&commands);
        if let Some(position) = log.iter().position(|e| matches!(e, Event::Closed { .. })) {
            prop_assert_eq!(position, log.len() - 1);
        }
    }
}
