//! The pure decision core of the example ledger: commands in, events out, state folded from events.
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
//! Replace the ledger with your own domain, but keep that shape (the `decider-core` skill in
//! `.claude/skills/` scaffolds it).

// Kani builds with std; everything else builds the core without it.
#![cfg_attr(not(kani), no_std)]
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

extern crate alloc;

mod account;
mod amount;
mod command;
mod error;
mod event;

#[cfg(kani)]
mod proofs;

pub use account::{Account, decide, evolve, replay};
pub use amount::Amount;
pub use command::{Command, CommandId, CommandKind};
pub use error::{DomainError, ReplayError};
pub use event::Event;
