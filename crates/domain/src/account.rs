//! The account state machine: `decide` and `evolve`.
//!
//! An [`Account`] is two parts with different jobs, kept apart on purpose:
//!
//! - its [`Status`]: the small, copyable business state the rules read (unopened, open with a
//!   balance, closed). The rules in [`decide_status`] and [`evolve_status`] work on it alone, which
//!   keeps them cheap enough for Kani to prove for every input.
//! - its [`Applied`] set: which commands already produced events. That is idempotency bookkeeping,
//!   checked by property tests and the shell's concurrency simulation rather than by proofs, because
//!   symbolic collections make model checking explode.
//!
//! Names here must not match a module of this crate: Aeneas, which translates the rules to Lean,
//! emits module-qualified names (`command.Command`) that a local or field of the same name would
//! shadow. That is why the money module is `money`, not `amount` (events have `amount` fields), and
//! why the rules' locals are `request` and `fact` rather than `command` and `event`.

use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use crate::{Amount, Command, CommandId, CommandKind, DomainError, Event, ReplayError};

/// The ids of every command that produced events. Retrying one of them is a no-op.
///
/// Ids are idempotency keys chosen by clients; they need not arrive in order. An earlier design
/// treated any id below the last one as already processed, which silently dropped commands when
/// two clients raced (found by the shell's deterministic simulation).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Applied(BTreeSet<CommandId>);

impl Applied {
    /// Returns `true` if the command with this id already produced events.
    #[must_use]
    pub fn contains(&self, id: CommandId) -> bool {
        self.0.contains(&id)
    }
}

/// The business state the ledger rules depend on.
///
/// The three variants make wrong states unrepresentable: a balance exists only while the account
/// is open, and a closed account has no balance to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    /// No `Opened` event yet.
    #[default]
    Unopened,
    /// Open, with its current balance.
    Open {
        /// The current balance.
        balance: Amount,
    },
    /// Closed for good.
    Closed,
}

/// One account: its business status plus the commands already applied to it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    status: Status,
    applied: Applied,
}

impl Account {
    /// Returns the business status.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// Returns the balance; unopened and closed accounts hold zero.
    #[must_use]
    pub const fn balance(&self) -> Amount {
        match self.status {
            Status::Open { balance } => balance,
            Status::Unopened | Status::Closed => Amount::ZERO,
        }
    }

    /// Returns `true` if the command with this id already produced events.
    #[must_use]
    pub fn has_applied(&self, id: CommandId) -> bool {
        self.applied.contains(id)
    }

    /// Returns the commands applied so far.
    #[must_use]
    pub const fn applied(&self) -> &Applied {
        &self.applied
    }
}

/// Decides which events a command produces, without changing anything.
///
/// A command whose id already produced events returns no events, so retries are safe. A rejected
/// command also returns no events, through the error; it is not recorded, so a retry decides again.
///
/// # Errors
///
/// Returns a [`DomainError`] when the command is not allowed in the current state.
pub fn decide(account: &Account, command: Command) -> Result<Vec<Event>, DomainError> {
    if account.has_applied(command.id) {
        return Ok(Vec::new());
    }
    decide_status(account.status, command).map(|event| vec![event])
}

/// The ledger rules: the one event a fresh command produces in this status, or why it can't.
///
/// # Errors
///
/// Returns a [`DomainError`] when the command is not allowed in this status.
pub fn decide_status(status: Status, request: Command) -> Result<Event, DomainError> {
    let at = request.id;
    match (status, request.kind) {
        (Status::Unopened, CommandKind::Open) => Ok(Event::Opened { at }),
        (
            Status::Unopened,
            CommandKind::Deposit(_) | CommandKind::Withdraw(_) | CommandKind::Close,
        ) => Err(DomainError::NotOpen),
        (Status::Open { .. }, CommandKind::Open) => Err(DomainError::AlreadyOpen),
        (Status::Open { balance }, CommandKind::Deposit(added)) => {
            decide_deposit(balance, added).map(|()| Event::Deposited { at, amount: added })
        }
        (Status::Open { balance }, CommandKind::Withdraw(requested)) => {
            decide_withdraw(balance, requested).map(|()| Event::Withdrew {
                at,
                amount: requested,
            })
        }
        (Status::Open { balance }, CommandKind::Close) => {
            if balance.is_zero() {
                Ok(Event::Closed { at })
            } else {
                Err(DomainError::NonZeroBalance { balance })
            }
        }
        (
            Status::Closed,
            CommandKind::Open
            | CommandKind::Deposit(_)
            | CommandKind::Withdraw(_)
            | CommandKind::Close,
        ) => Err(DomainError::AccountClosed),
    }
}

fn decide_deposit(balance: Amount, added: Amount) -> Result<(), DomainError> {
    if added.is_zero() {
        return Err(DomainError::ZeroAmount);
    }
    balance
        .checked_add(added)
        .map(|_| ())
        .ok_or(DomainError::BalanceOverflow)
}

fn decide_withdraw(balance: Amount, requested: Amount) -> Result<(), DomainError> {
    if requested.is_zero() {
        return Err(DomainError::ZeroAmount);
    }
    balance
        .checked_sub(requested)
        .map(|_| ())
        .ok_or(DomainError::InsufficientFunds { balance, requested })
}

/// Folds one event into the account.
///
/// # Errors
///
/// Returns [`ReplayError::UnexpectedEvent`] when the event cannot follow the current state or its
/// command was already applied, which means the stored history is corrupt.
pub fn evolve(account: Account, event: &Event) -> Result<Account, ReplayError> {
    let unexpected = ReplayError::UnexpectedEvent { event: *event };
    if account.has_applied(event.command_id()) {
        return Err(unexpected);
    }
    let status = evolve_status(account.status, *event).ok_or(unexpected)?;
    let mut applied = account.applied;
    applied.0.insert(event.command_id());
    Ok(Account { status, applied })
}

/// The ledger rules for history: the status after one event, or `None` if the event is impossible.
#[must_use]
pub fn evolve_status(status: Status, fact: Event) -> Option<Status> {
    match (status, fact) {
        (Status::Unopened, Event::Opened { .. }) => Some(Status::Open {
            balance: Amount::ZERO,
        }),
        (Status::Open { balance }, Event::Deposited { amount, .. }) => balance
            .checked_add(amount)
            .map(|balance| Status::Open { balance }),
        (Status::Open { balance }, Event::Withdrew { amount, .. }) => balance
            .checked_sub(amount)
            .map(|balance| Status::Open { balance }),
        (Status::Open { balance }, Event::Closed { .. }) if balance.is_zero() => {
            Some(Status::Closed)
        }
        (Status::Unopened | Status::Open { .. } | Status::Closed, _) => None,
    }
}

/// Folds a whole history, oldest event first, into an account.
///
/// # Errors
///
/// Returns the first [`ReplayError`] met; see [`evolve`].
pub fn replay<'a>(events: impl IntoIterator<Item = &'a Event>) -> Result<Account, ReplayError> {
    events.into_iter().try_fold(Account::default(), evolve)
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{Account, Status, decide, evolve, replay};
    use crate::{Amount, Command, CommandId, CommandKind, DomainError, Event};

    fn command(id: u64, kind: CommandKind) -> Command {
        Command {
            id: CommandId::new(id),
            kind,
        }
    }

    /// An open account with `balance`, built from real events (opened by command 1).
    fn open_with(balance: u64) -> Account {
        let mut events = alloc::vec![Event::Opened {
            at: CommandId::new(1)
        }];
        if balance > 0 {
            events.push(Event::Deposited {
                at: CommandId::new(2),
                amount: Amount::new(balance),
            });
        }
        replay(&events).expect("a valid history")
    }

    #[test]
    fn withdrawing_more_than_the_balance_is_rejected() {
        let result = decide(
            &open_with(10),
            command(3, CommandKind::Withdraw(Amount::new(11))),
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
    fn an_applied_command_id_is_a_no_op() {
        let result = decide(
            &open_with(10),
            command(2, CommandKind::Deposit(Amount::new(5))),
        );
        assert_eq!(result, Ok(Vec::new()));
    }

    #[test]
    fn a_lower_id_that_was_never_applied_is_still_decided() {
        // Another client's command 5 landed first; command 4 must not be mistaken for a retry.
        let account = evolve(
            open_with(10),
            &Event::Deposited {
                at: CommandId::new(5),
                amount: Amount::new(1),
            },
        )
        .expect("a valid event");
        let result = decide(&account, command(4, CommandKind::Deposit(Amount::new(3))));
        assert_eq!(
            result,
            Ok(alloc::vec![Event::Deposited {
                at: CommandId::new(4),
                amount: Amount::new(3)
            }])
        );
    }

    #[test]
    fn a_closed_account_rejects_everything() {
        let closed = evolve(
            open_with(0),
            &Event::Closed {
                at: CommandId::new(3),
            },
        )
        .expect("valid");
        assert_eq!(closed.status(), Status::Closed);
        let result = decide(&closed, command(4, CommandKind::Deposit(Amount::new(1))));
        assert_eq!(result, Err(DomainError::AccountClosed));
    }

    #[test]
    fn a_close_event_with_money_left_is_corrupt_history() {
        let open = Status::Open {
            balance: Amount::new(5),
        };
        assert_eq!(
            super::evolve_status(
                open,
                Event::Closed {
                    at: CommandId::new(9)
                }
            ),
            None
        );
        let empty = Status::Open {
            balance: Amount::ZERO,
        };
        assert_eq!(
            super::evolve_status(
                empty,
                Event::Closed {
                    at: CommandId::new(9)
                }
            ),
            Some(Status::Closed)
        );
    }

    #[test]
    fn evolve_rejects_an_event_whose_command_was_already_applied() {
        let event = Event::Deposited {
            at: CommandId::new(1),
            amount: Amount::new(5),
        };
        assert!(evolve(open_with(0), &event).is_err());
    }
}
