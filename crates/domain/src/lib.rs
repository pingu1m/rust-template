//! The pure decision core of the example domain: commands in, events out, state folded from events.
//!
//! This crate must not depend on I/O, clocks, randomness or any runtime crate. Three things enforce
//! that mechanically:
//!
//! - It is `no_std`: the compiler refuses files, network, clocks, environment and threads here.
//! - `cargo xtask layers` refuses runtime, clock, randomness, network and storage crates.
//! - Raw integer arithmetic and slice indexing are denied below, so overflow and out-of-bounds
//!   panics can't slip in; use checked operations and the newtypes.
//!
//! Every function here is total and deterministic, which is what makes the core cheap to test with
//! properties and to prove with Kani (see `specs/ledger.md`).
//!
//! The shape is the decider pattern:
//!
//! - [`decide`] turns the current [`Account`] and a [`Command`] into events or a [`DomainError`].
//! - [`evolve`] folds one [`Event`] into the [`Account`]; [`replay`] folds a whole history.
//!
//! Around it, four pure pieces the shell builds on: [`upcast`] reads every stored version of an
//! event, [`project`] folds the [`AccountSummary`] read model, [`invariants`] holds the spec's
//! invariants as predicates that the property tests and `replay-check` share, and [`describe`]
//! spells an outcome in the contract vocabulary.
//!
//! Replace the example domain with your own, but keep that shape (the `decider-core` skill in
//! `.agents/skills/` scaffolds it).

#![no_std]
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

extern crate alloc;

mod account;
mod command;
mod error;
mod event;
pub mod invariants;
mod money;
mod outcome;
mod projection;
mod upcasting;

#[cfg(kani)]
mod proofs;

pub use account::{Account, Applied, Status, decide, decide_status, evolve, evolve_status, replay};
pub use command::{Command, CommandId, CommandKind};
pub use error::{DomainError, ReplayError};
pub use event::Event;
pub use money::Amount;
pub use outcome::describe;
pub use projection::{AccountSummary, catch_up, project};
pub use upcasting::{CURRENT_EVENT_VERSION, StoredEvent, UpcastError, encode, upcast};
