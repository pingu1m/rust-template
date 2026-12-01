//! Events: facts that happened to an account. The event log is the source of truth.

use crate::{Amount, CommandId};

/// A fact recorded in the account's history.
///
/// Every event carries the id of the command that caused it, so replaying the history also
/// restores which commands were already processed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The account was opened with a zero balance.
    Opened {
        /// The command that opened it.
        at: CommandId,
    },
    /// Money was added.
    Deposited {
        /// The command that caused it.
        at: CommandId,
        /// How much was added.
        amount: Amount,
    },
    /// Money was taken out.
    Withdrew {
        /// The command that caused it.
        at: CommandId,
        /// How much was taken out.
        amount: Amount,
    },
    /// The account was closed; it accepts no further changes.
    Closed {
        /// The command that closed it.
        at: CommandId,
    },
}

impl Event {
    /// Returns the id of the command that caused this event.
    #[must_use]
    pub const fn command_id(&self) -> CommandId {
        match *self {
            Self::Opened { at }
            | Self::Deposited { at, .. }
            | Self::Withdrew { at, .. }
            | Self::Closed { at } => at,
        }
    }
}
