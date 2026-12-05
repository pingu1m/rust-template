//! Golden corpus files (`contracts/events/ledger/v1/*.json`): one stream of stored events each.
//!
//! The format is shared with the sibling templates, so it is read strictly: exactly the keys
//! `stream_id` and `events`, and per event exactly `stream_version`, `event_type`,
//! `event_version` and `payload`. Each event is upcast by the core; an event this core can't read
//! stays in the result as its [`UpcastError`], so a caller can report it.

use domain::{Event, UpcastError};
use serde_json::{Map, Value};

use crate::codec::decode;

/// The keys of a corpus file, in no particular order.
const STREAM_KEYS: [&str; 2] = ["stream_id", "events"];
/// The keys of one stored event in a corpus file.
const EVENT_KEYS: [&str; 4] = ["stream_version", "event_type", "event_version", "payload"];

/// One corpus stream: its id and its events, oldest first, each upcast or unreadable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusStream {
    /// The stream's id.
    pub stream_id: String,
    /// Every stored event, upcast to the current domain event or the reason it can't be.
    pub events: Vec<Result<Event, UpcastError>>,
}

/// Parses a corpus file and upcasts its events.
///
/// # Errors
///
/// Returns what is wrong when the text is not a well-formed corpus stream.
pub fn read_corpus_stream(text: &str) -> Result<CorpusStream, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let stream = exact_object(&value, &STREAM_KEYS, "the stream")?;
    let stream_id = stream
        .get("stream_id")
        .and_then(Value::as_str)
        .ok_or("`stream_id` must be a string")?
        .to_owned();
    let events = stream
        .get("events")
        .and_then(Value::as_array)
        .ok_or("`events` must be an array")?
        .iter()
        .enumerate()
        .map(|(index, stored)| read_event(stored).map_err(|e| format!("event {index}: {e}")))
        .collect::<Result<_, _>>()?;
    Ok(CorpusStream { stream_id, events })
}

fn read_event(stored: &Value) -> Result<Result<Event, UpcastError>, String> {
    let fields = exact_object(stored, &EVENT_KEYS, "an event")?;
    let positive = |key: &str| {
        fields
            .get(key)
            .and_then(Value::as_u64)
            .filter(|&number| number >= 1)
            .ok_or(format!("`{key}` must be a whole number of at least 1"))
    };
    positive("stream_version")?;
    let event_version = u32::try_from(positive("event_version")?)
        .map_err(|_too_big| "`event_version` is too big")?;
    let event_type = fields
        .get("event_type")
        .and_then(Value::as_str)
        .ok_or("`event_type` must be a string")?;
    let payload = fields
        .get("payload")
        .and_then(Value::as_object)
        .ok_or("`payload` must be an object")?;
    Ok(decode(event_type, event_version, payload))
}

/// The value as an object with exactly `keys`, or why it isn't one.
fn exact_object<'a>(
    value: &'a Value,
    keys: &[&str],
    what: &str,
) -> Result<&'a Map<String, Value>, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{what} must be an object"))?;
    let unexpected = object.keys().find(|key| !keys.contains(&key.as_str()));
    let missing = keys.iter().find(|key| !object.contains_key(**key));
    match (unexpected, missing) {
        (Some(key), _) => Err(format!("{what} has an unknown key `{key}`")),
        (None, Some(key)) => Err(format!("{what} is missing `{key}`")),
        (None, None) => Ok(object),
    }
}

#[cfg(test)]
mod tests {
    use super::read_corpus_stream;

    #[test]
    fn an_unknown_key_or_a_zero_version_is_refused() {
        let extra = r#"{"stream_id": "a", "events": [], "note": 1}"#;
        assert!(read_corpus_stream(extra).is_err());
        let zero = r#"{"stream_id": "a", "events": [
            {"stream_version": 0, "event_type": "AccountOpened", "event_version": 1,
             "payload": {"at": 1}}]}"#;
        assert!(read_corpus_stream(zero).is_err());
    }

    #[test]
    fn an_unknown_event_version_is_kept_as_unreadable() {
        let newer = r#"{"stream_id": "a", "events": [
            {"stream_version": 1, "event_type": "AccountOpened", "event_version": 9,
             "payload": {"at": 1}}]}"#;
        let stream = read_corpus_stream(newer).expect("a well-formed stream");
        assert!(matches!(stream.events.as_slice(), [Err(_)]));
    }
}
