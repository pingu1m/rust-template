//! Integration tests for the decision core: one test binary per crate, to keep link times short.
//!
//! - `properties`: invariants from `specs/ledger.md`, checked over generated command histories.
//! - `contracts`: the human-owned acceptance scenarios in `contracts/ledger/`.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers state expectations"
)]

mod contracts;
mod properties;
