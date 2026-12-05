//! The spec's invariants over a recorded history, as plain predicates.
//!
//! The property tests and `replay-check` call the same functions, so the check that runs against a
//! real store is the one the gate runs on generated histories. Every name [`violated_invariants`]
//! returns is an invariant id from `specs/ledger.md`, or one of the projection ids listed in
//! `docs/persistence.md`.

use alloc::vec::Vec;

use crate::{Account, AccountSummary, Event, Status, catch_up, replay};

/// The id reported when the history does not replay at all; no other check can run then.
pub const REPLAY_MATCHES: &str = "replay-matches";
/// The id of the balance rule checked by [`conserves_value`].
pub const CONSERVATION: &str = "conservation";
/// The id of the close rule checked by [`no_event_follows_a_close`].
pub const CLOSED_IS_FINAL: &str = "closed-is-final";
/// The id of the projection rule checked by [`summary_matches_account`] and
/// [`stored_summary_agrees`].
pub const PROJECTION_MATCHES_REPLAY: &str = "projection-matches-replay";

/// `conservation`: the balance is accepted deposits minus withdrawals, never below zero.
#[must_use]
pub fn conserves_value(account: &Account, log: &[Event]) -> bool {
    let fresh = catch_up(AccountSummary::default(), log);
    fresh
        .deposited
        .checked_sub(fresh.withdrawn)
        .is_some_and(|net| net == u128::from(account.balance().minor_units()))
}

/// `closed-is-final`: a close, if there is one, is the last event.
#[must_use]
pub fn no_event_follows_a_close(log: &[Event]) -> bool {
    let mut closes = log
        .iter()
        .enumerate()
        .filter(|(_, event)| matches!(event, Event::Closed { .. }));
    match (closes.next(), closes.next()) {
        (None, _) => true,
        (Some((index, _)), None) => index.checked_add(1) == Some(log.len()),
        (Some(_), Some(_)) => false,
    }
}

/// `projection-matches-replay`: a summary of the whole log agrees with the replayed account.
#[must_use]
pub fn summary_matches_account(summary: &AccountSummary, account: &Account, log: &[Event]) -> bool {
    let whole_log = u64::try_from(log.len()).is_ok_and(|len| len == summary.position);
    let net = summary.deposited.checked_sub(summary.withdrawn);
    whole_log
        && net == Some(u128::from(account.balance().minor_units()))
        && summary.closed == matches!(account.status(), Status::Closed)
}

/// A stored summary equals a fresh fold of the events up to its own position.
///
/// A summary that lags the log is not wrong; one that disagrees with the events it claims to have
/// folded is.
#[must_use]
pub fn stored_summary_agrees(stored: &AccountSummary, log: &[Event]) -> bool {
    usize::try_from(stored.position)
        .ok()
        .and_then(|position| log.get(..position))
        .is_some_and(|folded| catch_up(AccountSummary::default(), folded) == *stored)
}

/// Returns the id of every invariant `log` breaks, and checks `stored` against it when given.
#[must_use]
pub fn violated_invariants(log: &[Event], stored: Option<&AccountSummary>) -> Vec<&'static str> {
    let Ok(account) = replay(log) else {
        return alloc::vec![REPLAY_MATCHES];
    };
    let fresh = catch_up(AccountSummary::default(), log);
    let projection_holds = summary_matches_account(&fresh, &account, log)
        && stored.is_none_or(|summary| stored_summary_agrees(summary, log));
    [
        (CONSERVATION, conserves_value(&account, log)),
        (CLOSED_IS_FINAL, no_event_follows_a_close(log)),
        (PROJECTION_MATCHES_REPLAY, projection_holds),
    ]
    .into_iter()
    .filter_map(|(id, holds)| (!holds).then_some(id))
    .collect()
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{
        CLOSED_IS_FINAL, PROJECTION_MATCHES_REPLAY, REPLAY_MATCHES, conserves_value,
        summary_matches_account, violated_invariants,
    };
    use crate::{AccountSummary, Amount, CommandId, Event, replay};

    fn opened_and_funded() -> [Event; 2] {
        [
            Event::Opened {
                at: CommandId::new(1),
            },
            Event::Deposited {
                at: CommandId::new(2),
                amount: Amount::new(10),
            },
        ]
    }

    #[test]
    fn a_valid_history_breaks_nothing() {
        assert_eq!(
            violated_invariants(&opened_and_funded(), None),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn a_history_that_does_not_replay_reports_replay_matches() {
        let log = [Event::Deposited {
            at: CommandId::new(1),
            amount: Amount::new(1),
        }];
        assert_eq!(violated_invariants(&log, None), [REPLAY_MATCHES]);
    }

    #[test]
    fn a_stored_summary_that_disagrees_is_reported() {
        let wrong = AccountSummary {
            position: 2,
            deposited: 11,
            ..AccountSummary::default()
        };
        assert_eq!(
            violated_invariants(&opened_and_funded(), Some(&wrong)),
            [PROJECTION_MATCHES_REPLAY]
        );
        let lagging = AccountSummary {
            position: 1,
            ..AccountSummary::default()
        };
        assert_eq!(
            violated_invariants(&opened_and_funded(), Some(&lagging)),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn two_closes_break_closed_is_final() {
        let close = |id| Event::Closed {
            at: CommandId::new(id),
        };
        assert!(!super::no_event_follows_a_close(&[close(1), close(2)]));
        assert!(super::no_event_follows_a_close(&[close(1)]));
        assert!(!super::no_event_follows_a_close(&[
            close(1),
            opened_and_funded()[0]
        ]));
        assert_eq!(CLOSED_IS_FINAL, "closed-is-final");
    }

    #[test]
    fn an_account_that_does_not_match_its_log_breaks_conservation() {
        let account = replay(&opened_and_funded()).expect("a valid history");
        assert!(conserves_value(&account, &opened_and_funded()));
        assert!(!conserves_value(&account, &opened_and_funded()[..1]));
    }

    #[test]
    fn each_part_of_the_projection_rule_is_checked() {
        let log = opened_and_funded();
        let account = replay(&log).expect("a valid history");
        let right = AccountSummary {
            position: 2,
            deposited: 10,
            ..AccountSummary::default()
        };
        assert!(summary_matches_account(&right, &account, &log));
        let short = AccountSummary {
            position: 1,
            ..right
        };
        let rich = AccountSummary {
            deposited: 11,
            ..right
        };
        let closed = AccountSummary {
            closed: true,
            ..right
        };
        for wrong in [short, rich, closed] {
            assert!(
                !summary_matches_account(&wrong, &account, &log),
                "{wrong:?}"
            );
        }
    }
}
