//! Commands: requests to change an account.

use crate::Amount;

/// A client-chosen idempotency key: unique per account, but need not arrive in order.
///
/// A command whose id already produced events was applied: deciding it again produces no events,
/// which makes a retry safe. Any other id is a new command, lower than the last one or not.
///
/// ```
/// use domain::{Account, Amount, Command, CommandId, CommandKind, decide, evolve};
///
/// let run = |account: Account, id: u64, kind: CommandKind| {
///     let id = CommandId::new(id);
///     let events = decide(&account, Command { id, kind })?;
///     let after = events.iter().try_fold(account, evolve)?;
///     Ok::<_, Box<dyn std::error::Error>>((after, events.len()))
/// };
/// let (account, _) = run(Account::default(), 7, CommandKind::Open)?;
/// // A lower id arrives after a higher one, as when two clients race: it is a new command.
/// let (account, events) = run(account, 3, CommandKind::Deposit(Amount::new(10)))?;
/// assert_eq!(events, 1);
/// // The same id again is a retry.
/// let (_, events) = run(account, 3, CommandKind::Deposit(Amount::new(10)))?;
/// assert_eq!(events, 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommandId(u64);

impl CommandId {
    /// Creates a command id from its number.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// Returns the number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A request to change an account, tagged with its idempotency key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// The key that makes the command idempotent.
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
