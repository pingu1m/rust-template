//! The laws every [`EventStore`] must obey, written once and run against every store.
//!
//! `crates/app` runs them against `InMemoryStore` in the gate; `crates/store-pg` runs them against
//! Postgres in the `store-integration` CI job. A store that passes here can stand in for any other
//! behind the port. Each law returns `Err` with a sentence naming what broke, so a caller can
//! turn it into a test failure of its own kind.
//!
//! [`simulation`] is the deterministic concurrency simulation, generic over the store for the
//! same reason.

pub mod simulation;

use std::sync::Barrier;
use std::thread;

use app::{EventStore, StoreError};
use domain::{Amount, CommandId, Event};

/// A short valid history: open, deposit 10, withdraw 4.
fn sample_history() -> [Event; 3] {
    [
        Event::Opened {
            at: CommandId::new(1),
        },
        Event::Deposited {
            at: CommandId::new(2),
            amount: Amount::new(10),
        },
        Event::Withdrew {
            at: CommandId::new(3),
            amount: Amount::new(4),
        },
    ]
}

/// Runs every single-writer law, each on a fresh, empty store from `fresh`.
///
/// # Errors
///
/// Returns the first law the store breaks.
pub fn check_laws<S: EventStore>(mut fresh: impl FnMut() -> S) -> Result<(), String> {
    append_then_load_returns_the_events_in_order(&mut fresh())?;
    a_stale_append_conflicts_and_writes_nothing(&mut fresh())?;
    the_second_writer_at_the_same_length_loses(&mut fresh())?;
    Ok(())
}

/// Appending in two batches and loading gives every event, oldest first.
///
/// # Errors
///
/// Returns what the store got wrong.
pub fn append_then_load_returns_the_events_in_order(
    store: &mut impl EventStore,
) -> Result<(), String> {
    let history = sample_history();
    let (first, rest) = history.split_at(1);
    store
        .append(0, first)
        .map_err(|e| format!("first append: {e}"))?;
    store
        .append(first.len(), rest)
        .map_err(|e| format!("second append: {e}"))?;
    let loaded = store.load().map_err(|e| format!("load: {e}"))?;
    expect_history(&loaded, &history, "append then load")
}

/// An append with an expected length the store no longer has is a conflict and stores nothing.
///
/// # Errors
///
/// Returns what the store got wrong.
pub fn a_stale_append_conflicts_and_writes_nothing(
    store: &mut impl EventStore,
) -> Result<(), String> {
    let history = sample_history();
    let (first, rest) = history.split_at(1);
    store
        .append(0, first)
        .map_err(|e| format!("first append: {e}"))?;
    match store.append(0, rest) {
        Err(StoreError::Conflict {
            expected: 0,
            actual: 1,
        }) => {}
        other => return Err(format!("a stale append returned {other:?}, not a conflict")),
    }
    let loaded = store.load().map_err(|e| format!("load: {e}"))?;
    expect_history(&loaded, first, "after a conflict")
}

/// Two writers that loaded the same length: the first append wins, the second conflicts.
///
/// # Errors
///
/// Returns what the store got wrong.
pub fn the_second_writer_at_the_same_length_loses(
    store: &mut impl EventStore,
) -> Result<(), String> {
    let history = sample_history();
    let (opened, rest) = history.split_at(1);
    let (deposit, withdraw) = rest.split_at(1);
    store.append(0, opened).map_err(|e| format!("open: {e}"))?;
    store
        .append(1, deposit)
        .map_err(|e| format!("first writer: {e}"))?;
    if !matches!(store.append(1, withdraw), Err(StoreError::Conflict { .. })) {
        return Err("the second writer at the same length was not refused".to_owned());
    }
    let loaded = store.load().map_err(|e| format!("load: {e}"))?;
    expect_history(&loaded, &history[..2], "after two writers")
}

/// Two handles on one stream append at the same length at the same moment: exactly one wins, and
/// the other gets a conflict that reports the length the winner left.
///
/// The handles must share storage (two connections to one database), so this law needs a store
/// that can be opened twice; the in-memory store runs the sequential version above instead.
///
/// # Errors
///
/// Returns what the stores got wrong.
pub fn concurrent_appends_exactly_one_wins<S: EventStore + Send>(
    mut first: S,
    second: S,
) -> Result<(), String> {
    let history = sample_history();
    let (opened, rest) = history.split_at(1);
    let (deposit, _) = rest.split_at(1);
    first.append(0, opened).map_err(|e| format!("open: {e}"))?;
    let start = Barrier::new(2);
    let results: Vec<(S, Result<(), StoreError>)> = thread::scope(|scope| {
        let writers: Vec<_> = [first, second]
            .into_iter()
            .map(|mut store| {
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    let result = store.append(opened.len(), deposit);
                    (store, result)
                })
            })
            .collect();
        writers
            .into_iter()
            .filter_map(|writer| writer.join().ok())
            .collect()
    });
    let wins = results.iter().filter(|(_, result)| result.is_ok()).count();
    let expected_conflict = StoreError::Conflict {
        expected: 1,
        actual: 2,
    };
    let conflicts = results
        .iter()
        .filter(|(_, result)| result.as_ref().err() == Some(&expected_conflict))
        .count();
    if (wins, conflicts) != (1, 1) {
        let outcomes: Vec<_> = results.iter().map(|(_, result)| result).collect();
        return Err(format!(
            "two concurrent appends gave {outcomes:?}; expected one success and {expected_conflict:?}"
        ));
    }
    let loaded = results
        .first()
        .ok_or("both writers panicked")?
        .0
        .load()
        .map_err(|e| format!("load: {e}"))?;
    expect_history(&loaded, &history[..2], "after two concurrent appends")
}

fn expect_history(loaded: &[Event], expected: &[Event], when: &str) -> Result<(), String> {
    if loaded == expected {
        Ok(())
    } else {
        Err(format!("{when}: loaded {loaded:?}, expected {expected:?}"))
    }
}
