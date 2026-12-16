//! `ledger-http`: the ledger as an HTTP service.
//!
//! - `ledger-http serve` (the default) listens on `LEDGER_LISTEN` (default `127.0.0.1:8080`)
//!   and writes the bound address to stderr; `/version` reports `LEDGER_COMMIT` and `LEDGER_TAG`. It
//!   keeps events in Postgres when `LEDGER_DATABASE_URL` is set (apply `migrations/` first) and in
//!   memory otherwise, and exports telemetry only when `OTEL_EXPORTER_OTLP_ENDPOINT` is set.
//! - `ledger-http openapi` prints the API document (`contracts/api/ledger.openapi.json`).
//! - `ledger-http replay-check --database-url URL` re-checks every stream in a Postgres store.

use std::io::{self, Write};
use std::process::ExitCode;

use cli::replay_check::render;
use http_api::api::{Stores, VersionView, openapi_json, versioned_router};
use http_api::database_check::database_reports;
use http_api::telemetry::{self, ENDPOINT_VARIABLE};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tokio::runtime::{Handle, Runtime};

/// The address `serve` listens on without `LEDGER_LISTEN`.
const DEFAULT_LISTEN: &str = "127.0.0.1:8080";
/// The variable naming the address `serve` listens on.
const LISTEN_VARIABLE: &str = "LEDGER_LISTEN";
/// The PostgreSQL connection string; without it the service keeps events in memory.
const DATABASE_URL_VARIABLE: &str = "LEDGER_DATABASE_URL";
/// The commit the running build came from, which `/version` reports; `just deploy` sets it.
const COMMIT_VARIABLE: &str = "LEDGER_COMMIT";
/// The release tag of the running build, which `/version` reports; `just deploy` sets it.
const TAG_VARIABLE: &str = "LEDGER_TAG";
/// Printed for a command line this program does not understand.
const USAGE: &str = "usage: ledger-http [serve | openapi | replay-check --database-url URL]";
/// The exit code for a command line the program does not understand, as `sysexits.h` has it.
const USAGE_ERROR: u8 = 64;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let outcome = match words.as_slice() {
        [] | ["serve"] => serve(),
        ["openapi"] => write!(io::stdout(), "{}", openapi_json())
            .map(|()| ExitCode::SUCCESS)
            .map_err(|error| error.to_string()),
        ["replay-check", "--database-url", url] => replay_check(url),
        _ => {
            let _ignored = writeln!(io::stderr(), "{USAGE}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    outcome.unwrap_or_else(|error| {
        // Writing to stderr can itself fail; there is nowhere left to report that.
        let _ignored = writeln!(io::stderr(), "ledger-http: {error}");
        ExitCode::FAILURE
    })
}

/// Serves until interrupted, then flushes telemetry.
fn serve() -> Result<ExitCode, String> {
    // The OTLP exporters use a blocking HTTP client, which must be built outside the runtime.
    let endpoint = std::env::var(ENDPOINT_VARIABLE).ok();
    let installed = telemetry::init(endpoint.as_deref())?;
    let listen = std::env::var(LISTEN_VARIABLE).unwrap_or_else(|_unset| DEFAULT_LISTEN.to_owned());
    let database_url = std::env::var(DATABASE_URL_VARIABLE).ok();
    let served = runtime()?.block_on(async {
        let stores = match database_url {
            Some(url) => Stores::Postgres(connect(&url).await?, Handle::current()),
            None => Stores::in_memory(),
        };
        let listener = TcpListener::bind(&listen)
            .await
            .map_err(|error| format!("listen on {listen}: {error}"))?;
        let address = listener
            .local_addr()
            .map_err(|error| format!("listen on {listen}: {error}"))?;
        // The bound address, so a port of 0 is usable; a failed write doesn't stop the service.
        let _ignored = writeln!(io::stderr(), "ledger-http: listening on {address}");
        tracing::info!(%address, "serving");
        let build = VersionView::new(
            std::env::var(COMMIT_VARIABLE).ok(),
            std::env::var(TAG_VARIABLE).ok(),
        );
        axum::serve(listener, versioned_router(stores, build))
            .with_graceful_shutdown(shutdown_signal())
            .await
            .map_err(|error| error.to_string())
    });
    let flushed = installed.map_or(Ok(()), telemetry::Telemetry::shutdown);
    served.and(flushed).map(|()| ExitCode::SUCCESS)
}

/// Checks every stream in the database; fails when any breaks an invariant.
fn replay_check(url: &str) -> Result<ExitCode, String> {
    let reports = runtime()?.block_on(async {
        let pool = connect(url).await?;
        database_reports(&pool)
            .await
            .map_err(|error| error.to_string())
    })?;
    let (text, passed) = render(&reports);
    // Output that fails to print still leaves the exit code to tell the verdict.
    let _ignored = write!(io::stdout(), "{text}");
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn runtime() -> Result<Runtime, String> {
    Runtime::new().map_err(|error| format!("tokio runtime: {error}"))
}

async fn connect(url: &str) -> Result<sqlx::PgPool, String> {
    PgPoolOptions::new()
        .connect(url)
        .await
        .map_err(|error| format!("connect to the database: {error}"))
}

/// Resolves on Ctrl-C or, on Unix, SIGTERM (what a container runtime sends to stop).
async fn shutdown_signal() {
    let interrupt = async {
        let _ignored = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_unsupported) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}
