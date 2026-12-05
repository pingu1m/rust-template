//! The golden corpus (`contracts/events/ledger/v1/`): every stored event written by any earlier
//! version still upcasts, and each stream replays to the state in `expected-state.json`.

use std::fs;
use std::path::{Path, PathBuf};

use app::corpus::read_corpus_stream;
use domain::{AccountSummary, Event, Status, catch_up, replay};
use serde_json::Value;

/// The corpus file that holds the expected states rather than a stream.
const EXPECTED_STATE: &str = "expected-state.json";

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/events/ledger/v1")
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Unopened => "unopened",
        Status::Open { .. } => "open",
        Status::Closed => "closed",
    }
}

fn number(value: &Value, what: &str) -> u128 {
    value
        .as_u64()
        .map_or_else(|| panic!("{what} is a whole number"), u128::from)
}

fn check_stream(file: &str, expected: &Value) {
    let text = fs::read_to_string(corpus_dir().join(file)).expect("corpus file is readable");
    let stream = read_corpus_stream(&text).expect("corpus file is a well-formed stream");
    let log: Vec<Event> = stream
        .events
        .into_iter()
        .map(|event| event.unwrap_or_else(|error| panic!("{file}: {error}")))
        .collect();
    let account = replay(&log).unwrap_or_else(|error| panic!("{file}: {error}"));
    assert_eq!(status_name(account.status()), expected["status"], "{file}");
    assert_eq!(
        u128::from(account.balance().minor_units()),
        number(&expected["balance"], "balance"),
        "{file}"
    );
    let mut applied: Vec<u64> = log.iter().map(|event| event.command_id().get()).collect();
    applied.sort_unstable();
    let expected_applied: Vec<u64> = expected["applied"]
        .as_array()
        .expect("applied is a list")
        .iter()
        .map(|id| id.as_u64().expect("an id is a whole number"))
        .collect();
    assert_eq!(applied, expected_applied, "{file}");
    assert!(
        log.iter()
            .all(|event| account.has_applied(event.command_id()))
    );
    let summary = &expected["summary"];
    let projected = AccountSummary {
        position: summary["position"]
            .as_u64()
            .expect("position is a whole number"),
        deposited: number(&summary["deposited"], "deposited"),
        withdrawn: number(&summary["withdrawn"], "withdrawn"),
        closed: summary["closed"].as_bool().expect("closed is a boolean"),
    };
    assert_eq!(
        catch_up(AccountSummary::default(), &log),
        projected,
        "{file}"
    );
}

#[test]
fn every_corpus_stream_still_replays_to_its_expected_state() {
    let text = fs::read_to_string(corpus_dir().join(EXPECTED_STATE)).expect("expected state");
    let expected: Value = serde_json::from_str(&text).expect("expected state is JSON");
    let states = expected
        .as_object()
        .expect("expected state maps files to states");
    let mut streams: Vec<String> = fs::read_dir(corpus_dir())
        .expect("the corpus folder exists")
        .map(|entry| {
            entry
                .expect("a readable entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| Path::new(name).extension().is_some_and(|ext| ext == "json"))
        .filter(|name| name != EXPECTED_STATE)
        .collect();
    streams.sort();
    assert!(!streams.is_empty(), "the corpus holds at least one stream");
    for file in &streams {
        let state = states
            .get(file)
            .unwrap_or_else(|| panic!("{file} has no entry in {EXPECTED_STATE}"));
        check_stream(file, state);
    }
}
