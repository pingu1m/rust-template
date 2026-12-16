//! The HTTP API: one command endpoint and one read endpoint over the same `app::handle` as the CLI,
//! and `/version`, the build the service runs.
//!
//! Handlers hold no business logic: they parse the request, call the shell, and map each outcome
//! to a status and the core's stable error code. The API document ([`openapi_json`]) is the
//! contract in `contracts/api/ledger.openapi.json`, shared with the Python template.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use app::{EventStore, HandleError, InMemoryStore, StoreError};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use domain::{Account, Amount, Command, CommandId, CommandKind, Status, describe, replay};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgPool;
use store_pg::PgStore;
use tokio::runtime::Handle;
use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
use utoipa::openapi::{OpenApi as Document, RefOr};
use utoipa::{OpenApi, PartialSchema, ToSchema};

use crate::telemetry::handle_recorded;

/// The code for a body or path the boundary refuses, before any command is decided.
const INVALID_REQUEST: &str = "invalid-request";

/// The longest account id; ids are stream ids: short, URL-safe, no spaces.
const ACCOUNT_ID_MAX_LENGTH: usize = 64;

/// Where every account's events live: one in-memory store per account, or Postgres.
#[derive(Debug, Clone)]
pub enum Stores {
    /// In-memory stores, one request at a time so the length check holds.
    Memory(Arc<Mutex<HashMap<String, InMemoryStore>>>),
    /// A Postgres pool, and the runtime `PgStore` runs its queries on.
    Postgres(PgPool, Handle),
}

impl Stores {
    /// Fresh, empty in-memory stores.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::Memory(Arc::default())
    }

    /// Runs `work` on the account's store; blocking, so call it from `spawn_blocking`.
    fn with_store<T>(&self, account_id: &str, work: impl StoreWork<Output = T>) -> T {
        match self {
            Self::Memory(stores) => {
                let mut stores = stores.lock().unwrap_or_else(PoisonError::into_inner);
                work.run(stores.entry(account_id.to_owned()).or_default())
            }
            Self::Postgres(pool, runtime) => {
                work.run(&mut PgStore::new(pool.clone(), account_id, runtime.clone()))
            }
        }
    }
}

/// Work on one store, generic over the store type (a closure can't be).
trait StoreWork {
    type Output;
    fn run(self, store: &mut impl EventStore) -> Self::Output;
}

/// Handles one command, recording its telemetry.
struct Submit<'a> {
    account_id: &'a str,
    command: Command,
}

impl StoreWork for Submit<'_> {
    type Output = Result<Vec<domain::Event>, HandleError>;
    fn run(self, store: &mut impl EventStore) -> Self::Output {
        handle_recorded(store, self.account_id, self.command)
    }
}

/// Loads the account's history.
struct Load;

impl StoreWork for Load {
    type Output = Result<Vec<domain::Event>, StoreError>;
    fn run(self, store: &mut impl EventStore) -> Self::Output {
        store.load()
    }
}

/// An unsigned 64-bit integer, which JSON Schema spells as a non-negative integer.
struct Unsigned64;

impl PartialSchema for Unsigned64 {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::Integer)
            .minimum(Some(0))
            .into()
    }
}

impl ToSchema for Unsigned64 {}

/// The schema of a count: a non-negative integer, described.
fn event_count() -> ObjectBuilder {
    ObjectBuilder::new()
        .schema_type(Type::Integer)
        .minimum(Some(0))
        .description(Some("How many events the account's stream holds."))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum AccountStatus {
    Unopened,
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum CommandName {
    Open,
    Deposit,
    Withdraw,
    Close,
}

/// A command for one account. `amount` is required for deposit and withdraw, else absent.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct CommandRequest {
    /// Client-chosen idempotency key, unique per account.
    #[schema(value_type = Unsigned64)]
    id: u64,
    command: CommandName,
    /// Minor units, e.g. cents.
    #[schema(value_type = Unsigned64, required = false)]
    amount: Option<u64>,
}

/// An accepted command (or a safe retry) and its outcome in the contract vocabulary.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct CommandResult {
    #[schema(value_type = Unsigned64)]
    command_id: u64,
    /// `opened`, `deposited N`, `withdrew N`, `closed` or `no-op`.
    outcome: String,
}

/// An account's current state, replayed from its events.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct AccountView {
    account_id: String,
    status: AccountStatus,
    #[schema(value_type = Unsigned64)]
    balance: u64,
    #[schema(schema_with = event_count)]
    version: u64,
}

/// The build this service runs: the commit it was built from and, for a release, its tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionView {
    /// The full commit id, or `unknown` when nobody set it.
    pub commit: String,
    /// The release tag, such as `v1.2.3`, or empty outside a release.
    pub tag: String,
}

/// What `/version` reports as the commit when nobody set one (a dev run).
pub const UNKNOWN_COMMIT: &str = "unknown";

impl VersionView {
    /// The build named by `commit` and `tag`: an empty or missing commit is [`UNKNOWN_COMMIT`],
    /// a missing tag is empty.
    #[must_use]
    pub fn new(commit: Option<String>, tag: Option<String>) -> Self {
        Self {
            commit: commit
                .filter(|named| !named.is_empty())
                .unwrap_or_else(|| UNKNOWN_COMMIT.to_owned()),
            tag: tag.unwrap_or_default(),
        }
    }
}

/// Why a request was refused or failed. `code` is stable; `message` is for people.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ErrorBody {
    code: String,
    message: String,
}

/// The codes the HTTP boundary itself returns, before a command reaches the shell.
pub const BOUNDARY_CODES: &[&str] = &[INVALID_REQUEST];

/// The HTTP status of a store failure: 409 for a lost race, 500 otherwise.
#[must_use]
pub const fn store_error_status(error: &StoreError) -> StatusCode {
    match error {
        StoreError::Conflict { .. } => StatusCode::CONFLICT,
        StoreError::Unreadable(_) | StoreError::Unavailable(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// The HTTP status of a handled command that failed: 422 when the core refused it.
#[must_use]
pub const fn handle_error_status(error: &HandleError) -> StatusCode {
    match error {
        HandleError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
        HandleError::Corrupt(_) => StatusCode::INTERNAL_SERVER_ERROR,
        HandleError::Store(store) => store_error_status(store),
    }
}

/// A refusal or failure: its status and body.
#[derive(Debug)]
struct Failure(StatusCode, ErrorBody);

impl Failure {
    fn new(status: StatusCode, code: &str, message: impl Into<String>) -> Self {
        Self(
            status,
            ErrorBody {
                code: code.to_owned(),
                message: message.into(),
            },
        )
    }

    fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, INVALID_REQUEST, message)
    }

    fn from_store(error: &StoreError) -> Self {
        Self::new(store_error_status(error), error.code(), error.to_string())
    }

    fn from_handle(error: &HandleError) -> Self {
        let message = match error {
            HandleError::Rejected(rejection) => rejection.to_string(),
            HandleError::Corrupt(_) | HandleError::Store(_) => error.to_string(),
        };
        Self::new(handle_error_status(error), error.code(), message)
    }

    fn worker_lost() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "store-unavailable",
            "the request's worker stopped",
        )
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(self.1)).into_response()
    }
}

/// The service's routes over `stores`, reporting an unknown build at `/version`.
pub fn router(stores: Stores) -> Router {
    versioned_router(stores, VersionView::new(None, None))
}

/// The service's routes over `stores`, reporting `build` at `/version`.
pub fn versioned_router(stores: Stores, build: VersionView) -> Router {
    Router::new()
        .route("/accounts/{account_id}", get(get_account))
        .route("/accounts/{account_id}/commands", post(submit_command))
        .with_state(stores)
        .merge(
            Router::new()
                .route("/version", get(get_version))
                .with_state(build),
        )
}

/// Read the build this service runs
#[utoipa::path(
    get,
    path = "/version",
    operation_id = "getVersion",
    responses((status = 200, description = "Successful Response", body = VersionView))
)]
async fn get_version(State(build): State<VersionView>) -> Json<VersionView> {
    Json(build)
}

/// Whether `account_id` matches `^[A-Za-z0-9_-]{1,64}$`.
fn valid_account_id(account_id: &str) -> bool {
    (1..=ACCOUNT_ID_MAX_LENGTH).contains(&account_id.len())
        && account_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn checked_account_id(account_id: String) -> Result<String, Failure> {
    if valid_account_id(&account_id) {
        Ok(account_id)
    } else {
        Err(Failure::invalid(
            "path.account_id: must match ^[A-Za-z0-9_-]{1,64}$",
        ))
    }
}

/// The command `request` asks for, or why `amount` is wrong for it.
fn command_kind(request: &CommandRequest) -> Result<CommandKind, Failure> {
    match (request.command, request.amount) {
        (CommandName::Open, None) => Ok(CommandKind::Open),
        (CommandName::Deposit, Some(amount)) => Ok(CommandKind::Deposit(Amount::new(amount))),
        (CommandName::Withdraw, Some(amount)) => Ok(CommandKind::Withdraw(Amount::new(amount))),
        (CommandName::Close, None) => Ok(CommandKind::Close),
        (CommandName::Open | CommandName::Close, Some(_))
        | (CommandName::Deposit | CommandName::Withdraw, None) => Err(Failure::invalid(format!(
            "`amount` is wrong for `{}`",
            serde_json::to_value(request.command)
                .ok()
                .and_then(|name| name.as_str().map(str::to_owned))
                .unwrap_or_default()
        ))),
    }
}

/// Submit a command to an account
#[utoipa::path(
    post,
    path = "/accounts/{account_id}/commands",
    operation_id = "submitCommand",
    params(("account_id" = String, Path, pattern = r"^[A-Za-z0-9_-]{1,64}$")),
    request_body = CommandRequest,
    responses(
        (status = 200, description = "Successful Response", body = CommandResult),
        (status = 400, description = "The request is malformed: `invalid-request`.", body = ErrorBody),
        (status = 409, description = "Another writer appended first: `conflict`.", body = ErrorBody),
        (status = 422, description = "The example's rules refuse the command.", body = ErrorBody),
        (status = 500, description = "`corrupt-history` or `unreadable-event`.", body = ErrorBody),
    )
)]
async fn submit_command(
    State(stores): State<Stores>,
    Path(account_id): Path<String>,
    body: Bytes,
) -> Result<Json<CommandResult>, Failure> {
    let account_id = checked_account_id(account_id)?;
    let request: CommandRequest = serde_json::from_slice(&body)
        .map_err(|error| Failure::invalid(format!("body: {error}")))?;
    let command = Command {
        id: CommandId::new(request.id),
        kind: command_kind(&request)?,
    };
    let result = tokio::task::spawn_blocking(move || {
        stores.with_store(
            &account_id,
            Submit {
                account_id: &account_id,
                command,
            },
        )
    })
    .await
    .map_err(|_join| Failure::worker_lost())?;
    let events = result.map_err(|error| Failure::from_handle(&error))?;
    Ok(Json(CommandResult {
        command_id: request.id,
        outcome: describe(&Ok(events)),
    }))
}

/// Read an account's current state
#[utoipa::path(
    get,
    path = "/accounts/{account_id}",
    operation_id = "getAccount",
    params(("account_id" = String, Path, pattern = r"^[A-Za-z0-9_-]{1,64}$")),
    responses(
        (status = 200, description = "Successful Response", body = AccountView),
        (status = 400, description = "The request is malformed: `invalid-request`.", body = ErrorBody),
        (status = 500, description = "`corrupt-history` or `unreadable-event`.", body = ErrorBody),
    )
)]
async fn get_account(
    State(stores): State<Stores>,
    Path(account_id): Path<String>,
) -> Result<Json<AccountView>, Failure> {
    let account_id = checked_account_id(account_id)?;
    let loading = account_id.clone();
    let history = tokio::task::spawn_blocking(move || stores.with_store(&loading, Load))
        .await
        .map_err(|_join| Failure::worker_lost())?
        .map_err(|error| Failure::from_store(&error))?;
    let account = replay(&history).map_err(|error| {
        Failure::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "corrupt-history",
            error.to_string(),
        )
    })?;
    Ok(Json(view(account_id, &account, history.len())))
}

fn view(account_id: String, account: &Account, events: usize) -> AccountView {
    let status = match account.status() {
        Status::Unopened => AccountStatus::Unopened,
        Status::Open { .. } => AccountStatus::Open,
        Status::Closed => AccountStatus::Closed,
    };
    AccountView {
        account_id,
        status,
        balance: account.balance().minor_units(),
        version: u64::try_from(events).unwrap_or(u64::MAX),
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(submit_command, get_account, get_version),
    components(schemas(
        AccountStatus,
        AccountView,
        CommandName,
        CommandRequest,
        CommandResult,
        ErrorBody,
        Unsigned64,
        VersionView
    ))
)]
struct ApiDoc;

/// The API's title, version and summary, as the shared contract has them.
fn info() -> Value {
    serde_json::json!({
        "summary": "An event-sourced bank-account example.",
        "title": "ledger",
        "version": "1",
    })
}

/// The API document: keys sorted, two-space indent, a final newline, like the Python
/// template's generator, so the two backends' files can be compared byte for byte.
///
/// utoipa's `Info` has no `summary` and fills the rest from `Cargo.toml`, so `info` is set here;
/// and utoipa writes an empty `tags` list on each untagged operation, which is dropped.
#[must_use]
pub fn openapi_json() -> String {
    let document: Document = ApiDoc::openapi();
    let mut value = serde_json::to_value(document).unwrap_or_default();
    if let Some(fields) = value.as_object_mut() {
        fields.insert("info".to_owned(), info());
    }
    let operations = value
        .get_mut("paths")
        .and_then(Value::as_object_mut)
        .into_iter()
        .flat_map(|paths| paths.values_mut())
        .filter_map(Value::as_object_mut)
        .flat_map(|methods| methods.values_mut())
        .filter_map(Value::as_object_mut);
    for operation in operations {
        if operation
            .get("tags")
            .is_some_and(|tags| tags == &Value::Array(Vec::new()))
        {
            operation.remove("tags");
        }
    }
    let mut text = serde_json::to_string_pretty(&sorted(value)).unwrap_or_default();
    text.push('\n');
    text
}

/// `value` with every object's keys in sorted order, whatever the map type keeps.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(fields) => {
            let mut entries: Vec<_> = fields.into_iter().collect();
            entries.sort_by(|(left, _), (right, _)| left.cmp(right));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(key, item)| (key, sorted(item)))
                    .collect::<Map<_, _>>(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        scalar @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => scalar,
    }
}
