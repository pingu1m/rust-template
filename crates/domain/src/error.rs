//! Errors: why a command was rejected, or why a history cannot be replayed.

use crate::{Amount, Event};

/// Why a command was rejected. A rejected command produces no events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    /// The account is already open.
    AlreadyOpen,
    /// The account has not been opened yet.
    NotOpen,
    /// The account is closed and accepts no further changes.
    AccountClosed,
    /// Deposits and withdrawals must move a non-zero amount.
    ZeroAmount,
    /// The withdrawal would take the balance below zero.
    InsufficientFunds {
        /// The balance before the withdrawal.
        balance: Amount,
        /// The amount asked for.
        requested: Amount,
    },
    /// The deposit would make the balance too large to represent.
    BalanceOverflow,
    /// Only an account with a zero balance can be closed.
    NonZeroBalance {
        /// The balance at the time of the close request.
        balance: Amount,
    },
}

impl DomainError {
    /// Returns a stable, machine-readable code for this error.
    ///
    /// Codes are part of the public contract (`contracts/ledger/*.scenario` uses them). Add new
    /// codes; never rename or reuse one.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::AlreadyOpen => "already-open",
            Self::NotOpen => "not-open",
            Self::AccountClosed => "account-closed",
            Self::ZeroAmount => "zero-amount",
            Self::InsufficientFunds { .. } => "insufficient-funds",
            Self::BalanceOverflow => "balance-overflow",
            Self::NonZeroBalance { .. } => "non-zero-balance",
        }
    }
}

impl core::fmt::Display for DomainError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InsufficientFunds { balance, requested } => {
                write!(
                    f,
                    "insufficient funds: balance {balance}, requested {requested}"
                )
            }
            Self::NonZeroBalance { balance } => {
                write!(f, "cannot close an account with balance {balance}")
            }
            Self::AlreadyOpen
            | Self::NotOpen
            | Self::AccountClosed
            | Self::ZeroAmount
            | Self::BalanceOverflow => f.write_str(self.code()),
        }
    }
}

impl core::error::Error for DomainError {}

/// Why a stored history cannot be folded into an account.
///
/// `decide` never produces such a history, so this error means the event log is corrupt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayError {
    /// The event is not valid in the state reached so far.
    UnexpectedEvent {
        /// The event that could not be applied.
        event: Event,
    },
}

impl core::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnexpectedEvent { event } => write!(f, "corrupt history: unexpected {event:?}"),
        }
    }
}

impl core::error::Error for ReplayError {}
