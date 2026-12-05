# contracts/events/

The golden event corpus: stored events, exactly as a store keeps them, that every later version of
the core must still read. Shared in format and content with the sibling templates.

- `ledger/v1/*.json`: one stream each, with every event's `stream_version`, `event_type`,
  `event_version` and weak-schema `payload`.
- `ledger/v1/expected-state.json`: for each corpus file, the state its events replay to (status,
  balance, applied command ids) and the account summary they project to.

Files here are **append-only**. `cargo xtask tidy` fails the gate when a corpus file is modified or
deleted (`xtask/src/append_only.rs`); `expected-state.json` may only grow at its end. A new event
version adds a new file (or a new `v2/` folder) and a new case in `crates/domain/src/upcasting.rs`,
never an edit here.

Checked by `crates/app/tests/it/corpus.rs` (the gate) and by
`cargo run -p cli -- replay-check contracts/events/ledger/v1` (also in the gate).
