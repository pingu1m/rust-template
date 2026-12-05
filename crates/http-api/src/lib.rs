//! The HTTP service shell around the ledger core.
//!
//! - [`api`]: the routes, their error mapping and the API document (`OpenAPI` 3.1).
//! - [`database_check`]: `replay-check` over every stream in a Postgres store.
//! - [`telemetry`]: OTLP traces and metrics and JSON logs, off unless an endpoint is configured.

pub mod api;
pub mod database_check;
pub mod telemetry;
