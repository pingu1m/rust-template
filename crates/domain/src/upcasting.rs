//! Stored events: how an event is written to a store, and how every stored version is read back.
//!
//! A store keeps each event as a [`StoredEvent`]: a type name, a schema version and a weak-schema
//! payload. [`encode`] writes the current version; [`upcast`] reads every version this core still
//! knows into the current domain [`Event`], or returns an [`UpcastError`]. Both are pure and total.
//!
//! Changing an event (`docs/persistence.md`): add payload fields with defaults only; a rename or a
//! removal is a new `event_version`, read by a new case in [`upcast`]; never change what an old
//! version means. The golden corpus in `contracts/events/ledger/` holds old events every version
//! must read.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};

use crate::{Amount, CommandId, Event};

/// The `event_version` [`encode`] writes. Raise it only together with a new case in [`upcast`].
pub const CURRENT_EVENT_VERSION: u32 = 1;

/// The stored type name of [`Event::Opened`], shared with the sibling templates' corpus.
const OPENED: &str = "AccountOpened";
/// The stored type name of [`Event::Deposited`].
const DEPOSITED: &str = "Deposited";
/// The stored type name of [`Event::Withdrew`].
const WITHDREW: &str = "Withdrew";
/// The stored type name of [`Event::Closed`], shared with the sibling templates' corpus.
const CLOSED: &str = "AccountClosed";

/// The payload field holding the id of the command that caused the event.
const AT: &str = "at";
/// The payload field holding a deposit's or withdrawal's amount in minor units.
const AMOUNT: &str = "amount";

/// One event as a store keeps it: type name, schema version and payload.
///
/// The payload keeps only the fields that are unsigned 64-bit integers; the shell's decoder drops
/// every other field, so a field of the wrong type reads as missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEvent {
    /// The event's type name, for example `Deposited`.
    pub event_type: String,
    /// The schema version the payload was written with.
    pub event_version: u32,
    /// The payload's fields by name.
    pub payload: BTreeMap<String, u64>,
}

/// A stored event this core cannot read: an unknown type or version, or a malformed payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcastError {
    /// The stored type name.
    pub event_type: String,
    /// The stored schema version.
    pub event_version: u32,
}

impl UpcastError {
    /// Returns the stable, machine-readable code for this error.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        "unreadable-event"
    }
}

impl core::fmt::Display for UpcastError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{}: {} version {}",
            self.code(),
            self.event_type,
            self.event_version
        )
    }
}

impl core::error::Error for UpcastError {}

/// Writes `event` as the current version of its stored form.
#[must_use]
pub fn encode(event: &Event) -> StoredEvent {
    let (event_type, amount) = match *event {
        Event::Opened { .. } => (OPENED, None),
        Event::Deposited { amount, .. } => (DEPOSITED, Some(amount)),
        Event::Withdrew { amount, .. } => (WITHDREW, Some(amount)),
        Event::Closed { .. } => (CLOSED, None),
    };
    let mut payload = BTreeMap::new();
    payload.insert(AT.to_string(), event.command_id().get());
    if let Some(moved) = amount {
        payload.insert(AMOUNT.to_string(), moved.minor_units());
    }
    StoredEvent {
        event_type: event_type.to_string(),
        event_version: CURRENT_EVENT_VERSION,
        payload,
    }
}

/// Reads a stored event of any known version as the current domain event.
///
/// Payload fields this version does not know are ignored, so a newer writer's additions don't
/// break an older reader.
///
/// # Errors
///
/// Returns an [`UpcastError`] for an unknown type or version, or a payload missing a field.
pub fn upcast(record: &StoredEvent) -> Result<Event, UpcastError> {
    let unreadable = || UpcastError {
        event_type: record.event_type.clone(),
        event_version: record.event_version,
    };
    if record.event_version != CURRENT_EVENT_VERSION {
        return Err(unreadable());
    }
    let at = CommandId::new(*record.payload.get(AT).ok_or_else(unreadable)?);
    let amount = || {
        record
            .payload
            .get(AMOUNT)
            .map(|&units| Amount::new(units))
            .ok_or_else(unreadable)
    };
    match record.event_type.as_str() {
        OPENED => Ok(Event::Opened { at }),
        DEPOSITED => Ok(Event::Deposited {
            at,
            amount: amount()?,
        }),
        WITHDREW => Ok(Event::Withdrew {
            at,
            amount: amount()?,
        }),
        CLOSED => Ok(Event::Closed { at }),
        _ => Err(unreadable()),
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;

    use super::{StoredEvent, UpcastError, encode, upcast};
    use crate::{Amount, CommandId, Event};

    fn deposit() -> Event {
        Event::Deposited {
            at: CommandId::new(3),
            amount: Amount::new(100),
        }
    }

    #[test]
    fn an_unknown_version_is_unreadable() {
        let mut record = encode(&deposit());
        record.event_version = 2;
        let error = upcast(&record).expect_err("version 2 is unknown");
        assert_eq!(
            error,
            UpcastError {
                event_type: "Deposited".to_string(),
                event_version: 2
            }
        );
        assert_eq!(error.code(), "unreadable-event");
        assert_eq!(error.to_string(), "unreadable-event: Deposited version 2");
    }

    #[test]
    fn a_missing_amount_or_an_unknown_type_is_unreadable() {
        let mut record = encode(&deposit());
        record.payload.remove("amount");
        assert!(upcast(&record).is_err());
        let unknown = StoredEvent {
            event_type: "Frozen".to_string(),
            ..encode(&deposit())
        };
        assert!(upcast(&unknown).is_err());
    }

    #[test]
    fn unknown_payload_fields_are_ignored() {
        let mut record = encode(&deposit());
        record.payload.insert("currency".to_string(), 978);
        assert_eq!(upcast(&record), Ok(deposit()));
    }
}
