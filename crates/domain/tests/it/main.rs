//! Integration tests for the decision core: one test binary per crate, to keep link times short.
//!
//! - `properties`: invariants from `specs/ledger.md`, checked over generated command histories.
//! - `contracts`: the human-owned acceptance scenarios in `contracts/ledger/`.
//! - `lean_oracle`: differential test against the Lean reference model, and the model against the
//!   scenarios (ignored unless it's built).
//! - `errors`: the stable error messages.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers state expectations"
)]

mod contracts;
mod errors;
mod lean_oracle;
mod properties;
