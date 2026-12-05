//! JSON payloads for stored events: the one place a store's JSON meets the core's
//! [`StoredEvent`].
//!
//! The core's payload holds unsigned 64-bit integers only. [`stored_event`] keeps the JSON fields
//! that are such integers and drops the rest, so a field of the wrong type (a string, a negative
//! number, a float) reads as missing and `domain::upcast` reports the event as unreadable.

use std::collections::BTreeMap;

use domain::{Event, StoredEvent, UpcastError, encode, upcast};
use serde_json::{Map, Value};

/// Builds the core's stored event from its type, version and JSON payload.
#[must_use]
pub fn stored_event(
    event_type: &str,
    event_version: u32,
    payload: &Map<String, Value>,
) -> StoredEvent {
    let fields = payload
        .iter()
        .filter_map(|(name, value)| value.as_u64().map(|number| (name.clone(), number)))
        .collect::<BTreeMap<_, _>>();
    StoredEvent {
        event_type: event_type.to_owned(),
        event_version,
        payload: fields,
    }
}

/// Returns the JSON payload of a stored event.
#[must_use]
pub fn payload_json(record: &StoredEvent) -> Value {
    let fields = record
        .payload
        .iter()
        .map(|(name, &number)| (name.clone(), Value::from(number)));
    Value::Object(fields.collect())
}

/// Reads one stored row (type, version, JSON payload) back into a domain event.
///
/// # Errors
///
/// Returns the core's [`UpcastError`] when this core cannot read the event.
pub fn decode(
    event_type: &str,
    event_version: u32,
    payload: &Map<String, Value>,
) -> Result<Event, UpcastError> {
    upcast(&stored_event(event_type, event_version, payload))
}

/// Writes a domain event as its stored type name, version and JSON payload.
#[must_use]
pub fn encode_json(event: &Event) -> (String, u32, Value) {
    let record = encode(event);
    let payload = payload_json(&record);
    (record.event_type, record.event_version, payload)
}

#[cfg(test)]
mod tests {
    use domain::{Amount, CommandId, Event};
    use serde_json::{Value, json};

    use super::{decode, encode_json};

    #[test]
    fn an_encoded_event_decodes_to_itself() {
        let event = Event::Withdrew {
            at: CommandId::new(u64::MAX),
            amount: Amount::new(u64::MAX),
        };
        let (event_type, version, payload) = encode_json(&event);
        let Value::Object(fields) = payload else {
            panic!("a payload is an object");
        };
        assert_eq!(decode(&event_type, version, &fields), Ok(event));
    }

    #[test]
    fn a_field_of_the_wrong_type_reads_as_missing() {
        let Value::Object(fields) = json!({ "at": "1", "amount": 5 }) else {
            panic!("an object");
        };
        assert!(decode("Deposited", 1, &fields).is_err());
        let Value::Object(negative) = json!({ "at": 1, "amount": -5 }) else {
            panic!("an object");
        };
        assert!(decode("Deposited", 1, &negative).is_err());
    }
}
