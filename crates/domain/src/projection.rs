//! A read model: an account summary projected from the event log, with its tracking position.
//!
//! A projection is another fold over the same events, kept apart from the state `decide` reads.
//! Its `position` is the tracking record: how many events of the log it has already folded. A
//! shell that stores the summary and its position in one write can restart and resume from that
//! position without counting an event twice.

use crate::Event;

/// Lifetime totals for one account, and how far into its log they reach.
///
/// The totals are `u128`, not [`crate::Amount`]s: a lifetime total may exceed the balance range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccountSummary {
    /// How many events of the log this summary has folded.
    pub position: u64,
    /// Every accepted deposit, in minor units.
    pub deposited: u128,
    /// Every accepted withdrawal, in minor units.
    pub withdrawn: u128,
    /// Whether the account is closed.
    pub closed: bool,
}

/// Folds the next event of the log into the summary and advances its position by one.
// Saturating, so the fold stays total: reaching 2^64 events or 2^128 minor units is not possible
// for a log a store can hold.
#[must_use]
pub fn project(summary: AccountSummary, event: &Event) -> AccountSummary {
    let advanced = AccountSummary {
        position: summary.position.saturating_add(1),
        ..summary
    };
    match *event {
        Event::Opened { .. } => advanced,
        Event::Deposited { amount, .. } => AccountSummary {
            deposited: summary
                .deposited
                .saturating_add(u128::from(amount.minor_units())),
            ..advanced
        },
        Event::Withdrew { amount, .. } => AccountSummary {
            withdrawn: summary
                .withdrawn
                .saturating_add(u128::from(amount.minor_units())),
            ..advanced
        },
        Event::Closed { .. } => AccountSummary {
            closed: true,
            ..advanced
        },
    }
}

/// Folds the events of `log` after the summary's position, oldest first.
///
/// Events the summary has already seen are skipped, so delivering the same log again, or resuming
/// after a restart, gives the same summary as one uninterrupted pass.
#[must_use]
pub fn catch_up(summary: AccountSummary, log: &[Event]) -> AccountSummary {
    let seen = usize::try_from(summary.position).unwrap_or(usize::MAX);
    log.iter().skip(seen).fold(summary, project)
}

#[cfg(test)]
mod tests {
    use super::{AccountSummary, catch_up};
    use crate::{Amount, CommandId, Event};

    #[test]
    fn catching_up_twice_counts_nothing_twice() {
        let log = [
            Event::Opened {
                at: CommandId::new(1),
            },
            Event::Deposited {
                at: CommandId::new(2),
                amount: Amount::new(5),
            },
        ];
        let once = catch_up(AccountSummary::default(), &log);
        assert_eq!(catch_up(once, &log), once);
        assert_eq!(once.position, 2);
        assert_eq!(once.deposited, 5);
    }
}
