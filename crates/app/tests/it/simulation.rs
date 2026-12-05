//! Deterministic simulation of two clients racing on the in-memory store.
//!
//! The simulation itself lives in `store_laws::simulation`, so the same interleavings also run
//! against Postgres (`crates/store-pg/tests/it/postgres.rs`). This file runs it in the gate and
//! keeps the proof that it catches a store that loses updates.

use app::{EventStore, InMemoryStore, StoreError};
use domain::{Amount, CommandKind, Event, replay};
use proptest::prelude::*;
use store_laws::simulation::{Client, check_interleaving, command_kinds, schedules, simulate};

proptest! {
    /// Under any interleaving: the history replays, every command a client was told was applied
    /// really is in the history, and no command id appears twice.
    #[test]
    fn concurrent_clients_never_lose_or_duplicate_commands(
        first in command_kinds(),
        second in command_kinds(),
        schedule in schedules(),
    ) {
        check_interleaving(InMemoryStore::default(), first, second, &schedule)
            .map_err(TestCaseError::fail)?;
    }
}

/// A broken store that ignores the expected length, to show the simulation catches lost updates.
#[derive(Debug, Default)]
struct StoreWithoutLengthCheck {
    events: Vec<Event>,
}

impl EventStore for StoreWithoutLengthCheck {
    fn load(&self) -> Result<Vec<Event>, StoreError> {
        Ok(self.events.clone())
    }

    fn append(&mut self, _expected_len: usize, events: &[Event]) -> Result<(), StoreError> {
        self.events.extend_from_slice(events);
        Ok(())
    }
}

#[test]
fn the_simulation_catches_a_store_that_loses_updates() {
    // Both clients load the same opened account with 10, then both withdraw 10.
    let open_and_fund = Client::new(vec![
        CommandKind::Open,
        CommandKind::Deposit(Amount::new(10)),
    ]);
    let (mut store, _) = simulate(
        StoreWithoutLengthCheck::default(),
        [open_and_fund, Client::new(vec![])],
        &[],
        &mut 0,
    )
    .expect("the broken store still loads and appends");
    let withdraw = || Client::new(vec![CommandKind::Withdraw(Amount::new(10))]);
    let mut fresh_id = 100;
    let mut clients = [withdraw(), withdraw()];
    for step in [0, 1, 0, 1] {
        clients[step]
            .step(&mut store, &mut fresh_id)
            .expect("each step runs");
    }
    let history = store.load().expect("loads");
    assert!(
        replay(&history).is_err(),
        "two withdrawals of the whole balance must not both be stored"
    );
}
