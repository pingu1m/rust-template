//! The account state machine: `decide` and `evolve`.

use alloc::vec;
use alloc::vec::Vec;

use crate::{Amount, Command, CommandId, CommandKind, DomainError, Event, ReplayError};

/// The state of one account, folded from its events.
///
/// The three variants make wrong states unrepresentable: a balance exists only while the account
/// is open, and a closed account has no balance to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Account {
    /// No `Opened` event yet.
    #[default]
    Unopened,
    /// Open, with its balance and the last processed command.
    Open {
        /// The current balance.
        balance: Amount,
        /// The id of the last command that produced events.
        last: CommandId,
    },
    /// Closed for good.
    Closed {
        /// The id of the command that closed it.
        last: CommandId,
    },
}

impl Account {
    /// Returns the balance; unopened and closed accounts hold zero.
    #[must_use]
    pub const fn balance(&self) -> Amount {
        match *self {
            Self::Open { balance, .. } => balance,
            Self::Unopened | Self::Closed { .. } => Amount::ZERO,
        }
    }

    /// Returns the id of the last command that produced events, if any.
    #[must_use]
    pub const fn last_command(&self) -> Option<CommandId> {
        match *self {
            Self::Unopened => None,
            Self::Open { last, .. } | Self::Closed { last } => Some(last),
        }
    }
}

/// Decides which events a command produces, without changing anything.
///
/// A command whose id is not newer than the last processed one returns no events, so retries are
/// safe. A rejected command also returns no events, through the error.
///
/// # Errors
///
/// Returns a [`DomainError`] when the command is not allowed in the current state.
pub fn decide(account: &Account, command: Command) -> Result<Vec<Event>, DomainError> {
    if account
        .last_command()
        .is_some_and(|last| command.id <= last)
    {
        return Ok(Vec::new());
    }
    let at = command.id;
    match (*account, command.kind) {
        (Account::Unopened, CommandKind::Open) => Ok(vec![Event::Opened { at }]),
        (
            Account::Unopened,
            CommandKind::Deposit(_) | CommandKind::Withdraw(_) | CommandKind::Close,
        ) => Err(DomainError::NotOpen),
        (Account::Open { .. }, CommandKind::Open) => Err(DomainError::AlreadyOpen),
        (Account::Open { balance, .. }, CommandKind::Deposit(amount)) => {
            decide_deposit(balance, amount).map(|()| vec![Event::Deposited { at, amount }])
        }
        (Account::Open { balance, .. }, CommandKind::Withdraw(amount)) => {
            decide_withdraw(balance, amount).map(|()| vec![Event::Withdrew { at, amount }])
        }
        (Account::Open { balance, .. }, CommandKind::Close) => {
            if balance.is_zero() {
                Ok(vec![Event::Closed { at }])
            } else {
                Err(DomainError::NonZeroBalance { balance })
            }
        }
        (
            Account::Closed { .. },
            CommandKind::Open
            | CommandKind::Deposit(_)
            | CommandKind::Withdraw(_)
            | CommandKind::Close,
        ) => Err(DomainError::AccountClosed),
    }
}

fn decide_deposit(balance: Amount, amount: Amount) -> Result<(), DomainError> {
    if amount.is_zero() {
        return Err(DomainError::ZeroAmount);
    }
    balance
        .checked_add(amount)
        .map(|_| ())
        .ok_or(DomainError::BalanceOverflow)
}

fn decide_withdraw(balance: Amount, amount: Amount) -> Result<(), DomainError> {
    if amount.is_zero() {
        return Err(DomainError::ZeroAmount);
    }
    balance
        .checked_sub(amount)
        .map(|_| ())
        .ok_or(DomainError::InsufficientFunds {
            balance,
            requested: amount,
        })
}

/// Folds one event into the account.
///
/// # Errors
///
/// Returns [`ReplayError::UnexpectedEvent`] when the event cannot follow the current state, which
/// means the stored history is corrupt.
pub fn evolve(account: Account, event: &Event) -> Result<Account, ReplayError> {
    let unexpected = ReplayError::UnexpectedEvent { event: *event };
    let is_newer = account
        .last_command()
        .is_none_or(|last| event.command_id() > last);
    if !is_newer {
        return Err(unexpected);
    }
    match (account, *event) {
        (Account::Unopened, Event::Opened { at }) => Ok(Account::Open {
            balance: Amount::ZERO,
            last: at,
        }),
        (Account::Open { balance, .. }, Event::Deposited { at, amount }) => balance
            .checked_add(amount)
            .map(|balance| Account::Open { balance, last: at })
            .ok_or(unexpected),
        (Account::Open { balance, .. }, Event::Withdrew { at, amount }) => balance
            .checked_sub(amount)
            .map(|balance| Account::Open { balance, last: at })
            .ok_or(unexpected),
        (Account::Open { balance, .. }, Event::Closed { at }) if balance.is_zero() => {
            Ok(Account::Closed { last: at })
        }
        (Account::Unopened | Account::Open { .. } | Account::Closed { .. }, _) => Err(unexpected),
    }
}

/// Folds a whole history, oldest event first, into an account.
///
/// # Errors
///
/// Returns the first [`ReplayError`] met; see [`evolve`].
pub fn replay<'a>(events: impl IntoIterator<Item = &'a Event>) -> Result<Account, ReplayError> {
    events.into_iter().try_fold(Account::Unopened, evolve)
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{Account, decide, evolve};
    use crate::{Amount, Command, CommandId, CommandKind, DomainError, Event};

    fn command(id: u64, kind: CommandKind) -> Command {
        Command {
            id: CommandId::new(id),
            kind,
        }
    }

    fn open_with(balance: u64) -> Account {
        Account::Open {
            balance: Amount::new(balance),
            last: CommandId::new(1),
        }
    }

    #[test]
    fn withdrawing_more_than_the_balance_is_rejected() {
        let result = decide(
            &open_with(10),
            command(2, CommandKind::Withdraw(Amount::new(11))),
        );
        assert_eq!(
            result,
            Err(DomainError::InsufficientFunds {
                balance: Amount::new(10),
                requested: Amount::new(11)
            })
        );
    }

    #[test]
    fn an_old_command_id_is_a_no_op() {
        let result = decide(
            &open_with(10),
            command(1, CommandKind::Deposit(Amount::new(5))),
        );
        assert_eq!(result, Ok(Vec::new()));
    }

    #[test]
    fn a_closed_account_rejects_everything() {
        let closed = Account::Closed {
            last: CommandId::new(3),
        };
        let result = decide(&closed, command(4, CommandKind::Deposit(Amount::new(1))));
        assert_eq!(result, Err(DomainError::AccountClosed));
    }

    #[test]
    fn evolve_rejects_an_event_that_is_not_newer() {
        let event = Event::Deposited {
            at: CommandId::new(1),
            amount: Amount::new(5),
        };
        assert!(evolve(open_with(0), &event).is_err());
    }
}
