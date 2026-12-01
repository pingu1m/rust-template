//! Kani proof harnesses for the decision core. Built only under `cargo kani -p domain`.
//!
//! Each harness states one obligation from `specs/ledger.md` for all inputs, not samples. Every
//! harness has `kani::cover!` checks, so a proof cannot pass vacuously because its assumptions
//! rule out every interesting path.

use crate::{Account, Amount, Command, CommandId, CommandKind, Event, decide, evolve};

fn apply_all(account: Account, events: &[Event]) -> Option<Account> {
    let mut state = account;
    for event in events {
        state = evolve(state, event).ok()?;
    }
    Some(state)
}

/// Obligation `withdraw-conserves`: an accepted withdrawal lowers the balance by exactly the
/// amount, and the result is never below zero.
#[kani::proof]
#[kani::unwind(3)]
fn withdraw_conserves_value() {
    let balance = Amount::new(kani::any());
    let amount = Amount::new(kani::any());
    let last: u64 = kani::any();
    let id: u64 = kani::any();
    kani::assume(id > last);
    let account = Account::Open {
        balance,
        last: CommandId::new(last),
    };
    let command = Command {
        id: CommandId::new(id),
        kind: CommandKind::Withdraw(amount),
    };
    match decide(&account, command) {
        Ok(events) => {
            kani::cover!(!events.is_empty(), "a withdrawal is accepted");
            let after = apply_all(account, &events);
            assert!(after.is_some(), "decide's events always replay");
            if let Some(after) = after {
                assert_eq!(after.balance().checked_add(amount), Some(balance));
            }
        }
        Err(_) => kani::cover!(true, "a withdrawal is rejected"),
    }
}

/// Obligation `deposit-conserves`: an accepted deposit raises the balance by exactly the amount.
#[kani::proof]
#[kani::unwind(3)]
fn deposit_conserves_value() {
    let balance = Amount::new(kani::any());
    let amount = Amount::new(kani::any());
    let account = Account::Open {
        balance,
        last: CommandId::new(0),
    };
    let command = Command {
        id: CommandId::new(1),
        kind: CommandKind::Deposit(amount),
    };
    match decide(&account, command) {
        Ok(events) => {
            kani::cover!(!events.is_empty(), "a deposit is accepted");
            if let Some(after) = apply_all(account, &events) {
                assert_eq!(balance.checked_add(amount), Some(after.balance()));
            } else {
                panic!("decide's events always replay");
            }
        }
        Err(_) => kani::cover!(true, "a deposit is rejected"),
    }
}
