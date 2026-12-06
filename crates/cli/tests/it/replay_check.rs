//! `ledger replay-check`, run as the gate runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The exit code for a command line the program does not understand.
const USAGE_ERROR: i32 = 64;

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn replay_check(paths: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ledger"))
        .arg("replay-check")
        .args(paths)
        .output()
        .expect("the ledger binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A scratch folder for this test, emptied first.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ledger-replay-{name}-{}", std::process::id()));
    let _absent = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create scratch folder");
    dir
}

/// The names of the files in `dir` with this extension, sorted, leaving out `expected-state.json`.
fn file_names(dir: &Path, extension: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read the folder")
        .map(|entry| {
            entry
                .expect("a folder entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|ext| ext == extension)
                && name != "expected-state.json"
        })
        .collect();
    names.sort();
    names
}

#[test]
fn the_contracts_and_every_corpus_stream_pass() {
    let contracts = repo("contracts/ledger");
    let corpus = repo("contracts/events/ledger/v1");
    let output = replay_check(&[&contracts, &corpus]);
    let text = stdout(&output);
    let files = [
        file_names(&contracts, "scenario"),
        file_names(&corpus, "json"),
    ]
    .concat();
    let lines: Vec<&str> = text.lines().collect();
    assert!(output.status.success(), "{text}");
    assert_eq!(
        lines.len(),
        files.len(),
        "every scenario and every corpus stream: {text}"
    );
    for (line, file) in lines.iter().zip(&files) {
        assert!(
            line.contains(file.as_str()) && line.ends_with(": ok"),
            "{text}"
        );
    }
    assert!(
        text.contains("0001-open-deposit-withdraw-close.json (account-1): ok"),
        "{text}"
    );
    assert!(!text.contains("expected-state"), "{text}");
}

#[test]
fn a_corpus_stream_that_breaks_an_invariant_or_can_t_be_read_fails() {
    let dir = scratch("broken");
    let stream = |events: &str| format!(r#"{{"stream_id": "s", "events": [{events}]}}"#);
    let deposit_first = r#"{"stream_version": 1, "event_type": "Deposited", "event_version": 1,
                            "payload": {"at": 1, "amount": 5}}"#;
    let future = r#"{"stream_version": 1, "event_type": "AccountOpened", "event_version": 7,
                     "payload": {"at": 1}}"#;
    fs::write(dir.join("a-deposit-first.json"), stream(deposit_first)).expect("write");
    fs::write(dir.join("b-future.json"), stream(future)).expect("write");
    fs::write(dir.join("notes.txt"), "not a history").expect("write");
    let output = replay_check(&[&dir]);
    let text = stdout(&output);
    fs::remove_dir_all(&dir).expect("remove scratch folder");
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert_eq!(text.lines().count(), 2, "the .txt file is skipped: {text}");
    assert!(text.contains("FAILED replay-matches"), "{text}");
    assert!(
        text.contains("FAILED unreadable-event: AccountOpened version 7"),
        "{text}"
    );
}

#[test]
fn a_scenario_with_comments_passes_and_a_malformed_one_fails() {
    let dir = scratch("scenarios");
    fs::write(
        dir.join("good.scenario"),
        "# a comment\n\n1 open => opened\n",
    )
    .expect("write");
    fs::write(dir.join("bad.scenario"), "1 open\n").expect("write");
    let good = replay_check(&[&dir.join("good.scenario")]);
    let bad = replay_check(&[&dir.join("bad.scenario")]);
    let other = replay_check(&[&dir.join("missing.txt")]);
    fs::remove_dir_all(&dir).expect("remove scratch folder");
    assert!(good.status.success(), "{}", stdout(&good));
    assert!(stdout(&bad).contains("line 1: expected `<command> => <outcome>`"));
    assert_eq!(bad.status.code(), Some(1));
    assert_eq!(other.status.code(), Some(1));
}

#[test]
fn a_folder_s_pending_scenario_is_not_replayed() {
    let dir = scratch("pending");
    fs::write(dir.join("basic.scenario"), "1 open => opened\n").expect("write");
    fs::write(dir.join("next.scenario.pending"), "1 open\n").expect("write");
    let output = replay_check(&[&dir]);
    let text = stdout(&output);
    fs::remove_dir_all(&dir).expect("remove scratch folder");
    assert!(output.status.success(), "{text}");
    assert_eq!(text.lines().count(), 1, "only basic.scenario: {text}");
}

#[test]
fn no_paths_is_a_usage_error() {
    let output = replay_check(&[]);
    assert_eq!(output.status.code(), Some(USAGE_ERROR));
}
