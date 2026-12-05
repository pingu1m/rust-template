//! The error messages: each one is part of the stable error contract, next to its code.

use domain::{Amount, CommandId, DomainError, Event, ReplayError};

#[test]
fn every_domain_error_has_a_stable_message() {
    let cases = [
        (DomainError::AlreadyOpen, "already-open"),
        (DomainError::NotOpen, "not-open"),
        (DomainError::AccountClosed, "account-closed"),
        (DomainError::ZeroAmount, "zero-amount"),
        (
            DomainError::InsufficientFunds {
                balance: Amount::new(3),
                requested: Amount::new(5),
            },
            "insufficient funds: balance 3, requested 5",
        ),
        (DomainError::BalanceOverflow, "balance-overflow"),
        (
            DomainError::NonZeroBalance {
                balance: Amount::new(7),
            },
            "cannot close an account with balance 7",
        ),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message, "{error:?}");
    }
}

#[test]
fn a_replay_error_names_the_unexpected_event() {
    let error = ReplayError::UnexpectedEvent {
        event: Event::Opened {
            at: CommandId::new(1),
        },
    };
    assert_eq!(
        error.to_string(),
        "corrupt history: unexpected Opened { at: CommandId(1) }"
    );
}
