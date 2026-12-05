//! The error-code table in `docs/operations.md` lists exactly the codes the service can produce,
//! with the HTTP status each gets: the core's `DomainError` codes as `core` rows, the shell's
//! failure codes as `shell` rows, and the HTTP boundary's own codes as `http` rows. A new code
//! can't ship without a row, and a row can't outlive its code or misstate its status.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use app::{HandleError, StoreError};
use axum::http::StatusCode;
use domain::{Amount, CommandId, DomainError, Event, ReplayError, UpcastError};
use http_api::api::{BOUNDARY_CODES, handle_error_status};

/// The heading of the table in `docs/operations.md`.
const HEADING: &str = "## Error codes";

/// One value of every `DomainError` variant.
fn every_domain_error() -> Vec<DomainError> {
    let all = vec![
        DomainError::AlreadyOpen,
        DomainError::NotOpen,
        DomainError::AccountClosed,
        DomainError::ZeroAmount,
        DomainError::InsufficientFunds {
            balance: Amount::ZERO,
            requested: Amount::ZERO,
        },
        DomainError::BalanceOverflow,
        DomainError::NonZeroBalance {
            balance: Amount::ZERO,
        },
    ];
    // Exhaustive on purpose: a new variant stops this compiling until it is listed above.
    for error in &all {
        match error {
            DomainError::AlreadyOpen
            | DomainError::NotOpen
            | DomainError::AccountClosed
            | DomainError::ZeroAmount
            | DomainError::InsufficientFunds { .. }
            | DomainError::BalanceOverflow
            | DomainError::NonZeroBalance { .. } => {}
        }
    }
    all
}

/// One value of every shell failure, the same way.
fn every_shell_failure() -> Vec<HandleError> {
    let unreadable = UpcastError {
        event_type: String::new(),
        event_version: 0,
    };
    let corrupt = ReplayError::UnexpectedEvent {
        event: Event::Opened {
            at: CommandId::new(1),
        },
    };
    let all = vec![
        HandleError::Corrupt(corrupt),
        HandleError::Store(StoreError::Conflict {
            expected: 0,
            actual: 1,
        }),
        HandleError::Store(StoreError::Unreadable(unreadable)),
        HandleError::Store(StoreError::Unavailable(String::new())),
    ];
    for failure in &all {
        match failure {
            HandleError::Rejected(_)
            | HandleError::Corrupt(_)
            | HandleError::Store(
                StoreError::Conflict { .. }
                | StoreError::Unreadable(_)
                | StoreError::Unavailable(_),
            ) => {}
        }
    }
    all
}

/// One row: code, source and HTTP status.
type Row = (String, String, String);

/// The `(code, source, status)` rows of the table under [`HEADING`].
fn documented() -> BTreeSet<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/operations.md");
    let text = fs::read_to_string(path).expect("docs/operations.md is readable");
    let (_, after) = text
        .split_once(HEADING)
        .expect("the error-code heading exists");
    after
        .lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .filter_map(|line| {
            let mut cells = line.split('|').map(str::trim).skip(1);
            let code = cells.next()?.strip_prefix('`')?.strip_suffix('`')?;
            let source = cells.next()?.to_owned();
            let status = cells.nth(1)?.to_owned();
            Some((code.to_owned(), source, status))
        })
        .collect()
}

fn row(error: &HandleError, source: &str) -> Row {
    let status = handle_error_status(error).as_u16().to_string();
    (error.code().to_owned(), source.to_owned(), status)
}

#[test]
fn the_documented_error_codes_match_the_code() {
    let core = every_domain_error()
        .into_iter()
        .map(|e| row(&HandleError::Rejected(e), "core"));
    let shell = every_shell_failure().into_iter().map(|e| row(&e, "shell"));
    let boundary = BOUNDARY_CODES.iter().map(|code| {
        let status = StatusCode::BAD_REQUEST.as_u16().to_string();
        ((*code).to_owned(), "http".to_owned(), status)
    });
    let produced: BTreeSet<Row> = core.chain(shell).chain(boundary).collect();
    assert_eq!(documented(), produced);
}
