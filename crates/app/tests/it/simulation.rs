//! Deterministic simulation: two clients race on one event store.
//!
//! Each client works through its own list of commands. A step is one of: load the history, or
//! decide on the loaded state and try to append. A generated schedule says which client takes the
//! next step, so every interleaving is reproducible from proptest's seed, with no threads and no
//! timing. The checks are the ones concurrency bugs break: the stored history must replay, no
//! accepted command may be lost, and no command may be applied twice.

use std::collections::BTreeSet;

use app::{EventStore, InMemoryStore, StoreError};
use domain::{Account, Amount, Command, CommandId, CommandKind, Event, decide, replay};
use proptest::prelude::*;

/// What happened to a command, from its client's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// The client was told the command's events were appended (or that it was already applied).
    Applied(CommandId),
    /// The core rejected it; nothing should be stored.
    Rejected,
}

/// One simulated client.
#[derive(Debug)]
struct Client {
    commands: Vec<CommandKind>,
    next: usize,
    /// The command id for the command in flight, fixed across retries.
    in_flight: Option<CommandId>,
    /// The history length and state from the last load.
    loaded: Option<(usize, Account)>,
    fates: Vec<Fate>,
}

impl Client {
    fn new(commands: Vec<CommandKind>) -> Self {
        Self {
            commands,
            next: 0,
            in_flight: None,
            loaded: None,
            fates: Vec::new(),
        }
    }

    fn is_done(&self) -> bool {
        self.next >= self.commands.len()
    }

    /// Takes one step against the store. `fresh_id` hands out globally increasing ids.
    fn step(&mut self, store: &mut impl EventStore, fresh_id: &mut u64) {
        let Some(&kind) = self.commands.get(self.next) else {
            return;
        };
        let Some((len, account)) = self.loaded.take() else {
            let history = store.load().expect("the in-memory store always loads");
            let account = replay(&history).expect("the stored history replays");
            self.loaded = Some((history.len(), account));
            return;
        };
        let id = *self.in_flight.get_or_insert_with(|| {
            *fresh_id += 1;
            CommandId::new(*fresh_id)
        });
        match decide(&account, Command { id, kind }) {
            Ok(events) => match store.append(len, &events) {
                Ok(()) => self.finish(Fate::Applied(id)),
                // Someone appended first: reload and decide again, with the same id.
                Err(StoreError::Conflict { .. }) => {}
            },
            Err(_) => self.finish(Fate::Rejected),
        }
    }

    fn finish(&mut self, fate: Fate) {
        self.fates.push(fate);
        self.next += 1;
        self.in_flight = None;
    }
}

/// Runs two clients on one store following `schedule`, then lets them finish in turn.
fn simulate<S: EventStore>(
    mut store: S,
    mut clients: [Client; 2],
    schedule: &[bool],
) -> (S, [Client; 2]) {
    let mut fresh_id = 0;
    for &second in schedule {
        let client = &mut clients[usize::from(second)];
        client.step(&mut store, &mut fresh_id);
    }
    for _ in 0..1_000 {
        if clients.iter().all(Client::is_done) {
            break;
        }
        for client in &mut clients {
            client.step(&mut store, &mut fresh_id);
        }
    }
    (store, clients)
}

fn command_kinds() -> impl Strategy<Value = Vec<CommandKind>> {
    let kind = prop_oneof![
        1 => Just(CommandKind::Open),
        4 => (1_u64..50).prop_map(|n| CommandKind::Deposit(Amount::new(n))),
        4 => (1_u64..50).prop_map(|n| CommandKind::Withdraw(Amount::new(n))),
    ];
    prop::collection::vec(kind, 1..8)
}

/// The ids of every command that produced an event in the stored history.
fn stored_ids(history: &[Event]) -> BTreeSet<CommandId> {
    history.iter().map(Event::command_id).collect()
}

proptest! {
    /// Under any interleaving: the history replays, every command a client was told was applied
    /// really is in the history, and no command id appears twice.
    #[test]
    fn concurrent_clients_never_lose_or_duplicate_commands(
        first in command_kinds(),
        second in command_kinds(),
        schedule in prop::collection::vec(any::<bool>(), 0..60),
    ) {
        let clients = [Client::new(first), Client::new(second)];
        let (store, clients) = simulate(InMemoryStore::default(), clients, &schedule);
        let history = store.load().expect("the in-memory store always loads");
        prop_assert!(replay(&history).is_ok(), "the stored history must replay");
        let ids = stored_ids(&history);
        prop_assert_eq!(ids.len(), history.len(), "no command may be applied twice");
        for fate in clients.iter().flat_map(|client| &client.fates) {
            if let Fate::Applied(id) = fate {
                prop_assert!(ids.contains(id), "command {:?} was reported applied but is not stored", id);
            }
        }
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
    );
    let withdraw = || Client::new(vec![CommandKind::Withdraw(Amount::new(10))]);
    let mut fresh_id = 100;
    let mut clients = [withdraw(), withdraw()];
    for step in [0, 1, 0, 1] {
        clients[step].step(&mut store, &mut fresh_id);
    }
    let history = store.load().expect("loads");
    assert!(
        replay(&history).is_err(),
        "two withdrawals of the whole balance must not both be stored"
    );
}
