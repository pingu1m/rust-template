//! Deterministic simulation: two clients race on one event store.
//!
//! Each client works through its own list of commands. A step is one of: load the history, or
//! decide on the loaded state and try to append. A generated schedule says which client takes the
//! next step, so every interleaving is reproducible from proptest's seed, with no threads and no
//! timing. The checks are the ones concurrency bugs break: the stored history must replay, no
//! accepted command may be lost, and no command may be applied twice.

use std::collections::BTreeSet;

use app::{EventStore, StoreError};
use domain::{Account, Amount, Command, CommandId, CommandKind, Event, decide, replay};
use proptest::prelude::*;

/// How many rounds the clients get to finish after the schedule runs out; each round lets every
/// client take one step, and a client needs at most a few steps per command.
const FINISHING_ROUNDS: usize = 1_000;

/// What happened to a command, from its client's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// The client was told the command's events were appended (or that it was already applied).
    Applied(CommandId),
    /// The core rejected it; nothing should be stored.
    Rejected,
}

/// One simulated client.
#[derive(Debug)]
pub struct Client {
    commands: Vec<CommandKind>,
    next: usize,
    /// The command id for the command in flight, fixed across retries.
    in_flight: Option<CommandId>,
    /// The history length and state from the last load.
    loaded: Option<(usize, Account)>,
    fates: Vec<Fate>,
}

impl Client {
    /// A client that will send `commands` in order.
    #[must_use]
    pub const fn new(commands: Vec<CommandKind>) -> Self {
        Self {
            commands,
            next: 0,
            in_flight: None,
            loaded: None,
            fates: Vec::new(),
        }
    }

    /// Returns `true` once every command has an outcome.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.next >= self.commands.len()
    }

    /// Returns what happened to each finished command, in order.
    #[must_use]
    pub fn fates(&self) -> &[Fate] {
        &self.fates
    }

    /// Takes one step against the store. `fresh_id` hands out globally increasing ids.
    ///
    /// # Errors
    ///
    /// Returns a message when the store fails for any reason other than a conflict, or the stored
    /// history does not replay.
    pub fn step(&mut self, store: &mut impl EventStore, fresh_id: &mut u64) -> Result<(), String> {
        let Some(&kind) = self.commands.get(self.next) else {
            return Ok(());
        };
        let Some((len, account)) = self.loaded.take() else {
            let history = store.load().map_err(|e| format!("load: {e}"))?;
            let account = replay(&history).map_err(|e| format!("the stored history: {e}"))?;
            self.loaded = Some((history.len(), account));
            return Ok(());
        };
        let id = *self.in_flight.get_or_insert_with(|| {
            *fresh_id = fresh_id.saturating_add(1);
            CommandId::new(*fresh_id)
        });
        match decide(&account, Command { id, kind }) {
            Ok(events) => match store.append(len, &events) {
                Ok(()) => self.finish(Fate::Applied(id)),
                // Someone appended first: reload and decide again, with the same id.
                Err(StoreError::Conflict { .. }) => {}
                Err(error) => return Err(format!("append: {error}")),
            },
            Err(_) => self.finish(Fate::Rejected),
        }
        Ok(())
    }

    fn finish(&mut self, fate: Fate) {
        self.fates.push(fate);
        self.next = self.next.saturating_add(1);
        self.in_flight = None;
    }
}

/// Runs two clients on one store following `schedule`, then lets them finish in turn.
///
/// # Errors
///
/// Returns the first step that failed; see [`Client::step`].
pub fn simulate<S: EventStore>(
    mut store: S,
    mut clients: [Client; 2],
    schedule: &[bool],
    fresh_id: &mut u64,
) -> Result<(S, [Client; 2]), String> {
    for &second in schedule {
        let [first_client, second_client] = &mut clients;
        let client = if second { second_client } else { first_client };
        client.step(&mut store, fresh_id)?;
    }
    for _ in 0..FINISHING_ROUNDS {
        if clients.iter().all(Client::is_done) {
            break;
        }
        for client in &mut clients {
            client.step(&mut store, fresh_id)?;
        }
    }
    Ok((store, clients))
}

/// Generates one client's commands.
pub fn command_kinds() -> impl Strategy<Value = Vec<CommandKind>> {
    let kind = prop_oneof![
        1 => Just(CommandKind::Open),
        4 => (1_u64..50).prop_map(|n| CommandKind::Deposit(Amount::new(n))),
        4 => (1_u64..50).prop_map(|n| CommandKind::Withdraw(Amount::new(n))),
    ];
    prop::collection::vec(kind, 1..8)
}

/// Generates a schedule: which client takes each step.
pub fn schedules() -> impl Strategy<Value = Vec<bool>> {
    prop::collection::vec(any::<bool>(), 0..60)
}

/// Runs one interleaving on `store` and checks it: the history replays, every command a client
/// was told was applied is stored, and no command id appears twice.
///
/// # Errors
///
/// Returns the first check that failed.
pub fn check_interleaving(
    store: impl EventStore,
    first: Vec<CommandKind>,
    second: Vec<CommandKind>,
    schedule: &[bool],
) -> Result<(), String> {
    let clients = [Client::new(first), Client::new(second)];
    let (store, clients) = simulate(store, clients, schedule, &mut 0)?;
    let history = store.load().map_err(|e| format!("load: {e}"))?;
    if replay(&history).is_err() {
        return Err("the stored history must replay".to_owned());
    }
    let ids: BTreeSet<CommandId> = history.iter().map(Event::command_id).collect();
    if ids.len() != history.len() {
        return Err("no command may be applied twice".to_owned());
    }
    for fate in clients.iter().flat_map(Client::fates) {
        if let Fate::Applied(id) = fate
            && !ids.contains(id)
        {
            return Err(format!(
                "command {id:?} was reported applied but is not stored"
            ));
        }
    }
    Ok(())
}
