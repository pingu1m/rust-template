//! Integration tests for the shell: one test binary per crate, to keep link times short.
//!
//! - `simulation`: deterministic simulation of concurrent clients racing on one event store.

#![expect(clippy::expect_used, reason = "test helpers state expectations")]

mod simulation;
