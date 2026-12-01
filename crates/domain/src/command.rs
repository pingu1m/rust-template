//! Commands: requests to change an account.

use crate::Amount;

/// The client-chosen sequence number of a command.
///
/// Commands must arrive with strictly increasing ids. A repeated or older id means the command was
/// already processed, so deciding it again produces no events. This makes retries safe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommandId(u64);

impl CommandId {
    /// Creates a command id from its sequence number.
    #[must_use]
    pub const fn new(sequence: u64) -> Self {
        Self(sequence)
    }

    /// Returns the sequence number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A request to change an account, tagged with its sequence number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// The sequence number that makes the command idempotent.
    pub id: CommandId,
    /// What the command asks for.
    pub kind: CommandKind,
}

/// What a command asks the account to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// Open the account with a zero balance.
    Open,
    /// Add money to an open account.
    Deposit(Amount),
    /// Take money out of an open account, never below zero.
    Withdraw(Amount),
    /// Close an open account whose balance is zero.
    Close,
}
