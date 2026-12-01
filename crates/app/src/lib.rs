//! The imperative shell of the example ledger: it owns every effect, so the core stays pure.
//!
//! [`handle`] loads the history from an [`EventStore`], folds it with `domain::replay`, asks
//! `domain::decide` for new events and appends them. Storage sits behind a trait, so tests and
//! simulations use [`InMemoryStore`] and production can swap in a real backend without touching
//! callers.

use domain::{Command, DomainError, Event, ReplayError, decide, replay};

/// Where an account's events are kept.
pub trait EventStore {
    /// Returns the whole history, oldest event first.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] when the history cannot be read.
    fn load(&self) -> Result<Vec<Event>, StoreError>;

    /// Appends `events`, but only if the history still has `expected_len` events.
    ///
    /// The length check is optimistic concurrency: if another writer appended first, the caller
    /// gets [`StoreError::Conflict`] and must reload and decide again.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Conflict`] when the history changed since it was loaded.
    fn append(&mut self, expected_len: usize, events: &[Event]) -> Result<(), StoreError>;
}

/// Why the event store refused a read or a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    /// Another writer appended since the history was loaded.
    Conflict {
        /// The length the caller expected.
        expected: usize,
        /// The length the store actually has.
        actual: usize,
    },
}

impl core::fmt::Display for StoreError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Conflict { expected, actual } => {
                write!(f, "conflict: expected {expected} events, found {actual}")
            }
        }
    }
}

impl core::error::Error for StoreError {}

/// An event store held in memory, for tests, simulations and the example CLI.
#[derive(Debug, Default)]
pub struct InMemoryStore {
    events: Vec<Event>,
}

impl EventStore for InMemoryStore {
    fn load(&self) -> Result<Vec<Event>, StoreError> {
        Ok(self.events.clone())
    }

    fn append(&mut self, expected_len: usize, events: &[Event]) -> Result<(), StoreError> {
        if self.events.len() != expected_len {
            return Err(StoreError::Conflict {
                expected: expected_len,
                actual: self.events.len(),
            });
        }
        self.events.extend_from_slice(events);
        Ok(())
    }
}

/// Why handling a command failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleError {
    /// The core rejected the command.
    Rejected(DomainError),
    /// The stored history is corrupt.
    Corrupt(ReplayError),
    /// The store refused the read or the write.
    Store(StoreError),
}

impl From<DomainError> for HandleError {
    fn from(error: DomainError) -> Self {
        Self::Rejected(error)
    }
}

impl From<ReplayError> for HandleError {
    fn from(error: ReplayError) -> Self {
        Self::Corrupt(error)
    }
}

impl From<StoreError> for HandleError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl core::fmt::Display for HandleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Rejected(error) => write!(f, "rejected: {error}"),
            Self::Corrupt(error) => write!(f, "{error}"),
            Self::Store(error) => write!(f, "store: {error}"),
        }
    }
}

impl core::error::Error for HandleError {}

/// Handles one command end to end and returns the events it appended.
///
/// # Errors
///
/// Returns a [`HandleError`] when the command is rejected, the history is corrupt, or the store
/// refuses the write.
pub fn handle(store: &mut impl EventStore, command: Command) -> Result<Vec<Event>, HandleError> {
    let history = store.load()?;
    let account = replay(&history)?;
    let events = decide(&account, command)?;
    store.append(history.len(), &events)?;
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::{EventStore, HandleError, InMemoryStore, StoreError, handle};
    use domain::{Amount, Command, CommandId, CommandKind, DomainError};

    fn command(id: u64, kind: CommandKind) -> Command {
        Command {
            id: CommandId::new(id),
            kind,
        }
    }

    #[test]
    fn a_rejected_command_appends_nothing() {
        let mut store = InMemoryStore::default();
        handle(&mut store, command(1, CommandKind::Open)).expect("open succeeds");
        let result = handle(
            &mut store,
            command(2, CommandKind::Withdraw(Amount::new(1))),
        );
        assert!(matches!(
            result,
            Err(HandleError::Rejected(DomainError::InsufficientFunds { .. }))
        ));
        assert_eq!(store.load().expect("load succeeds").len(), 1);
    }

    #[test]
    fn a_stale_append_is_a_conflict() {
        let mut store = InMemoryStore::default();
        handle(&mut store, command(1, CommandKind::Open)).expect("open succeeds");
        let result = store.append(0, &[]);
        assert_eq!(
            result,
            Err(StoreError::Conflict {
                expected: 0,
                actual: 1
            })
        );
    }
}
