//! Integration tests for the `ledger` binary: one test binary per crate, to keep link times short.
//!
//! - `replay_check`: `ledger replay-check` passes on the contracts and the golden corpus, and fails
//!   on a history that breaks an invariant or can't be read.

#![expect(clippy::expect_used, reason = "test helpers state expectations")]

mod replay_check;
