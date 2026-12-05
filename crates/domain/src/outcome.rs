//! The contract vocabulary: how an outcome is spelled in `contracts/ledger/*.scenario`, the HTTP
//! API's `CommandResult.outcome` and the Lean oracle's output.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{DomainError, Event};

/// Spells a decision the way the scenario files do.
///
/// The spellings are `opened`, `deposited N`, `withdrew N`, `closed`, `no-op` (a safe retry) and
/// `error <code>`; a decision with several events joins them with `, `.
#[must_use]
pub fn describe(decision: &Result<Vec<Event>, DomainError>) -> String {
    match decision {
        Err(error) => format!("error {}", error.code()),
        Ok(events) if events.is_empty() => "no-op".to_string(),
        Ok(events) => events
            .iter()
            .map(describe_event)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn describe_event(event: &Event) -> String {
    match *event {
        Event::Opened { .. } => "opened".to_string(),
        Event::Deposited { amount, .. } => format!("deposited {amount}"),
        Event::Withdrew { amount, .. } => format!("withdrew {amount}"),
        Event::Closed { .. } => "closed".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;
    use alloc::vec::Vec;

    use super::describe;
    use crate::{Amount, CommandId, DomainError, Event};

    #[test]
    fn every_outcome_has_its_contract_spelling() {
        let at = CommandId::new(1);
        let amount = Amount::new(5);
        assert_eq!(describe(&Ok(Vec::new())), "no-op");
        assert_eq!(describe(&Err(DomainError::NotOpen)), "error not-open");
        let events = vec![
            Event::Opened { at },
            Event::Deposited { at, amount },
            Event::Withdrew { at, amount },
            Event::Closed { at },
        ];
        assert_eq!(
            describe(&Ok(events)),
            "opened, deposited 5, withdrew 5, closed"
        );
    }
}
