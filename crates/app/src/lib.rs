//! The imperative shell of the example ledger: it owns every effect, so the core stays pure.
//!
//! [`handle`] loads the history from an [`EventStore`], folds it with `domain::replay`, asks
//! `domain::decide` for new events and appends them. Storage sits behind a trait, so tests and
//! simulations use [`InMemoryStore`] and production can swap in a real backend without touching
//! callers. [`codec`] turns stored events into JSON and back for any store that keeps JSON, and
//! [`corpus`] reads the golden corpus files.

pub mod codec;
pub mod corpus;

use domain::{Command, DomainError, Event, ReplayError, UpcastError, decide, replay};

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// Another writer appended since the history was loaded.
    Conflict {
        /// The length the caller expected.
        expected: usize,
        /// The length the store actually has.
        actual: usize,
    },
    /// A stored event has a type or version this core cannot read; the stream needs an upcaster.
    Unreadable(UpcastError),
    /// The store could not be reached or failed; the message is for people, not for matching.
    Unavailable(String),
}

impl StoreError {
    /// Returns a stable, machine-readable code for this error, in the core's error vocabulary.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Conflict { .. } => "conflict",
            Self::Unreadable(error) => error.code(),
            Self::Unavailable(_) => "store-unavailable",
        }
    }
}

impl core::fmt::Display for StoreError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Conflict { expected, actual } => {
                write!(f, "conflict: expected {expected} events, found {actual}")
            }
            Self::Unreadable(error) => write!(f, "{error}"),
            Self::Unavailable(message) => write!(f, "store unavailable: {message}"),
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
#[derive(Debug, Clone, PartialEq, Eq)]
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

impl HandleError {
    /// Returns the stable code of the failure: the core's code for a rejection, otherwise the
    /// shell's (`corrupt-history`, or the store's code).
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Rejected(error) => error.code(),
            Self::Corrupt(_) => "corrupt-history",
            Self::Store(error) => error.code(),
        }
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
    fn every_handle_error_has_the_code_of_its_cause() {
        let corrupt = domain::ReplayError::UnexpectedEvent {
            event: domain::Event::Opened {
                at: CommandId::new(1),
            },
        };
        let codes = [
            HandleError::Rejected(DomainError::NotOpen).code(),
            HandleError::Corrupt(corrupt).code(),
            HandleError::Store(StoreError::Unavailable(String::new())).code(),
        ];
        assert_eq!(codes, ["not-open", "corrupt-history", "store-unavailable"]);
    }

    #[test]
    fn every_handle_error_has_a_stable_message() {
        let corrupt = domain::ReplayError::UnexpectedEvent {
            event: domain::Event::Opened {
                at: CommandId::new(1),
            },
        };
        let messages = [
            HandleError::Rejected(DomainError::NotOpen).to_string(),
            HandleError::Corrupt(corrupt).to_string(),
            HandleError::Store(StoreError::Unavailable("down".to_owned())).to_string(),
        ];
        assert_eq!(
            messages,
            [
                "rejected: not-open",
                "corrupt history: unexpected Opened { at: CommandId(1) }",
                "store: store unavailable: down",
            ]
        );
    }

    #[test]
    fn every_store_error_has_a_code_and_a_message() {
        let unreadable = domain::UpcastError {
            event_type: "Frozen".to_owned(),
            event_version: 1,
        };
        let cases = [
            (
                StoreError::Conflict {
                    expected: 0,
                    actual: 1,
                },
                "conflict",
                "conflict: expected 0 events, found 1",
            ),
            (
                StoreError::Unreadable(unreadable),
                "unreadable-event",
                "unreadable-event: Frozen version 1",
            ),
            (
                StoreError::Unavailable("down".to_owned()),
                "store-unavailable",
                "store unavailable: down",
            ),
        ];
        for (error, code, message) in cases {
            assert_eq!(error.code(), code);
            assert_eq!(error.to_string(), message);
        }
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
