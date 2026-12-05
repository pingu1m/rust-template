//! Integration tests for the shell: one test binary per crate, to keep link times short.
//!
//! - `corpus`: the golden event corpus still upcasts and replays to its expected states.
//! - `simulation`: deterministic simulation of concurrent clients racing on one event store.
//! - `store_laws`: the laws every event store obeys, run against the in-memory store.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers state expectations"
)]

mod corpus;
mod simulation;
mod store_laws;
