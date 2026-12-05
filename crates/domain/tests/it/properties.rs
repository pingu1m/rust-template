//! Property tests: the invariants in `specs/ledger.md`, checked over generated command histories.
//!
//! These are sampled evidence, not proofs; the Kani harnesses in `src/proofs.rs` prove the
//! per-command obligations for all inputs.

use domain::invariants::{self, conserves_value, stored_summary_agrees, summary_matches_account};
use domain::{
    Account, AccountSummary, Amount, Command, CommandId, CommandKind, Event, catch_up, decide,
    encode, evolve, replay, upcast,
};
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
    let mut account = Account::default();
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
        prop_assert!(conserves_value(&account, &log));
    }

    /// `idempotent-retry`: re-sending any command that produced events changes nothing.
    #[test]
    fn retrying_an_applied_command_is_a_no_op(commands in commands()) {
        let (account, log) = run(&commands);
        for command in commands.iter().filter(|c| log.iter().any(|e| e.command_id() == c.id)) {
            prop_assert_eq!(decide(&account, *command), Ok(Vec::new()));
        }
    }

    /// `closed-is-final`: after `Closed`, no further event is ever recorded.
    #[test]
    fn nothing_follows_a_close(commands in commands()) {
        let (_, log) = run(&commands);
        prop_assert!(invariants::no_event_follows_a_close(&log));
    }

    /// `projection-matches-replay`: the summary of the whole log agrees with the replayed account.
    #[test]
    fn the_summary_matches_the_replayed_account(commands in commands()) {
        let (account, log) = run(&commands);
        let summary = catch_up(AccountSummary::default(), &log);
        prop_assert!(summary_matches_account(&summary, &account, &log));
    }

    /// `projection-resumes`: stopping anywhere and catching up later gives the one-pass summary.
    #[test]
    fn a_summary_resumes_from_its_position(commands in commands(), cut in any::<prop::sample::Index>()) {
        let (_, log) = run(&commands);
        let stop = cut.index(log.len() + 1);
        let partial = catch_up(AccountSummary::default(), &log[..stop]);
        prop_assert!(stored_summary_agrees(&partial, &log));
        prop_assert_eq!(catch_up(partial, &log), catch_up(AccountSummary::default(), &log));
    }

    /// `old-events-replay`: every event written today reads back as itself.
    #[test]
    fn upcasting_an_encoded_event_gives_it_back(commands in commands()) {
        let (_, log) = run(&commands);
        for event in &log {
            prop_assert_eq!(upcast(&encode(event)), Ok(*event));
        }
    }
}
