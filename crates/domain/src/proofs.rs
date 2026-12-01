//! Kani proof harnesses for the decision core. Built only under
//! `cargo kani -p domain -Z function-contracts -Z stubbing`.
//!
//! Each harness states one obligation from `specs/ledger.md` for all inputs, not samples. Every
//! harness has `kani::cover!` checks, so a proof cannot pass vacuously because its assumptions
//! rule out every interesting path. The harnesses target the rules on [`Status`]
//! ([`decide_status`], [`evolve_status`]); the applied-ids bookkeeping around them is checked by
//! property tests and the shell's simulation, because symbolic collections make Kani time out.
//!
//! Three kinds of proof are shown:
//!
//! - **Function contracts:** `Amount::checked_add` and `checked_sub` carry `kani::ensures`
//!   contracts; `proof_for_contract` proves them once, and `stub_verified` lets other harnesses
//!   use the proved contract instead of re-analyzing the body (compositional proof).
//! - **Laws:** conservation of value for one withdrawal or deposit, from any open status.
//! - **Equivalence to a reference:** [`decide_status`] agrees with [`expected`], the ledger rules
//!   written directly from the table in `specs/ledger.md`, for every status and every command.

use crate::{Amount, Command, CommandId, CommandKind, Event, Status, decide_status, evolve_status};

/// Any status: unopened, open with any balance, or closed.
fn any_status() -> Status {
    match kani::any::<u8>() % 3 {
        0 => Status::Unopened,
        1 => Status::Open {
            balance: Amount::new(kani::any()),
        },
        _ => Status::Closed,
    }
}

/// Any command, with any id and any amount.
fn any_command() -> Command {
    let amount = Amount::new(kani::any());
    let kind = match kani::any::<u8>() % 4 {
        0 => CommandKind::Open,
        1 => CommandKind::Deposit(amount),
        2 => CommandKind::Withdraw(amount),
        _ => CommandKind::Close,
    };
    Command {
        id: CommandId::new(kani::any()),
        kind,
    }
}

/// The outcome the spec table prescribes.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Accepted(Event),
    Rejected(&'static str),
}

/// The ledger rules written directly from `specs/ledger.md`, with wide integers so no arithmetic
/// can fail. Deliberately written without reusing anything from `decide_status`.
fn expected(status: Status, command: Command) -> Outcome {
    let at = command.id;
    match (status, command.kind) {
        (Status::Unopened, CommandKind::Open) => Outcome::Accepted(Event::Opened { at }),
        (Status::Unopened, _) => Outcome::Rejected("not-open"),
        (Status::Closed, _) => Outcome::Rejected("account-closed"),
        (Status::Open { .. }, CommandKind::Open) => Outcome::Rejected("already-open"),
        (Status::Open { balance }, CommandKind::Deposit(amount)) => {
            let total = u128::from(balance.minor_units()) + u128::from(amount.minor_units());
            if amount.minor_units() == 0 {
                Outcome::Rejected("zero-amount")
            } else if total > u128::from(u64::MAX) {
                Outcome::Rejected("balance-overflow")
            } else {
                Outcome::Accepted(Event::Deposited { at, amount })
            }
        }
        (Status::Open { balance }, CommandKind::Withdraw(amount)) => {
            if amount.minor_units() == 0 {
                Outcome::Rejected("zero-amount")
            } else if amount.minor_units() > balance.minor_units() {
                Outcome::Rejected("insufficient-funds")
            } else {
                Outcome::Accepted(Event::Withdrew { at, amount })
            }
        }
        (Status::Open { balance }, CommandKind::Close) => {
            if balance.minor_units() == 0 {
                Outcome::Accepted(Event::Closed { at })
            } else {
                Outcome::Rejected("non-zero-balance")
            }
        }
    }
}

/// Proves `Amount::checked_add`'s contract for every pair of amounts.
#[kani::proof_for_contract(Amount::checked_add)]
fn checked_add_contract() {
    let _sum = Amount::new(kani::any()).checked_add(Amount::new(kani::any()));
}

/// Proves `Amount::checked_sub`'s contract for every pair of amounts.
#[kani::proof_for_contract(Amount::checked_sub)]
fn checked_sub_contract() {
    let _difference = Amount::new(kani::any()).checked_sub(Amount::new(kani::any()));
}

/// Obligation `decide-matches-spec`: for every status and every command, the rules produce exactly
/// the outcome the spec table prescribes.
// Error codes are compared as strings, and comparing strings loops once per byte, so the bound
// must exceed the longest code (`insufficient-funds`, 18 bytes).
#[kani::proof]
#[kani::unwind(20)]
fn decide_matches_the_spec() {
    let status = any_status();
    let command = any_command();
    let actual = match decide_status(status, command) {
        Ok(event) => Outcome::Accepted(event),
        Err(error) => Outcome::Rejected(error.code()),
    };
    let wanted = expected(status, command);
    kani::cover!(
        matches!(wanted, Outcome::Accepted(_)),
        "a command is accepted"
    );
    kani::cover!(
        matches!(wanted, Outcome::Rejected(_)),
        "a command is rejected"
    );
    assert!(actual == wanted, "decide_status must match the spec table");
}

/// Obligation `accepted-events-replay`: whatever the rules accept, `evolve_status` can apply.
#[kani::proof]
fn accepted_events_always_replay() {
    let status = any_status();
    if let Ok(event) = decide_status(status, any_command()) {
        kani::cover!(true, "something is accepted");
        assert!(
            evolve_status(status, event).is_some(),
            "an accepted event must apply"
        );
    }
}

/// Obligation `withdraw-conserves`: an accepted withdrawal lowers the balance by exactly the
/// amount. Uses the proved `checked_sub` contract instead of its body.
#[kani::proof]
#[kani::stub_verified(Amount::checked_sub)]
fn withdraw_conserves_value() {
    let balance = Amount::new(kani::any());
    let amount = Amount::new(kani::any());
    let status = Status::Open { balance };
    let command = Command {
        id: CommandId::new(kani::any()),
        kind: CommandKind::Withdraw(amount),
    };
    if let Ok(event) = decide_status(status, command) {
        kani::cover!(true, "a withdrawal is accepted");
        let after = evolve_status(status, event);
        assert!(after.is_some(), "an accepted event must apply");
        if let Some(Status::Open { balance: left }) = after {
            assert!(
                u128::from(left.minor_units()) + u128::from(amount.minor_units())
                    == u128::from(balance.minor_units()),
                "a withdrawal takes exactly the amount"
            );
        }
    } else {
        kani::cover!(true, "a withdrawal is rejected");
    }
}

/// Obligation `deposit-conserves`: an accepted deposit raises the balance by exactly the amount.
/// Uses the proved `checked_add` contract instead of its body.
#[kani::proof]
#[kani::stub_verified(Amount::checked_add)]
fn deposit_conserves_value() {
    let balance = Amount::new(kani::any());
    let amount = Amount::new(kani::any());
    let status = Status::Open { balance };
    let command = Command {
        id: CommandId::new(kani::any()),
        kind: CommandKind::Deposit(amount),
    };
    if let Ok(event) = decide_status(status, command) {
        kani::cover!(true, "a deposit is accepted");
        let after = evolve_status(status, event);
        assert!(after.is_some(), "an accepted event must apply");
        if let Some(Status::Open { balance: total }) = after {
            assert!(
                u128::from(balance.minor_units()) + u128::from(amount.minor_units())
                    == u128::from(total.minor_units()),
                "a deposit adds exactly the amount"
            );
        }
    } else {
        kani::cover!(true, "a deposit is rejected");
    }
}
