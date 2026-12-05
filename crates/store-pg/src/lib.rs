//! The Postgres event store and the account summary projection, with `sqlx`.
//!
//! The schema is `migrations/0001_events.sql`, embedded by [`migrate`]. One [`PgStore`] is one
//! account's stream, so it implements the same `app::EventStore` port as `InMemoryStore` and
//! passes the same laws (`crates/store-laws`).
//!
//! - Appending checks the stream's length and inserts `stream_version = expected + i` in one
//!   transaction. A concurrent writer that inserts the same version first makes the insert fail
//!   with a unique violation, which is the same `StoreError::Conflict` the in-memory store returns.
//! - Every stored event carries its `event_version` and is read back through `domain::upcast`.
//! - [`catch_up_summaries`] folds new events into `account_summaries` and moves the projection's
//!   checkpoint in the same transaction. It reads in `(transaction_id, global_position)` order and
//!   only rows older than every transaction still running, so an event that commits late is never
//!   skipped (`docs/persistence.md`, "The read rule").
//!
//! The port is synchronous and `sqlx` is not, so a store holds a Tokio runtime handle and blocks
//! on it. Call the port from a thread outside the runtime's workers (a plain thread, or
//! `tokio::task::spawn_blocking`).

mod projection;

use app::codec::{decode, encode_json};
use app::{EventStore, StoreError};
use domain::Event;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::migrate::MigrateError;
use tokio::runtime::Handle;

pub use projection::{PROJECTIONS, catch_up_summaries, load_summary, stream_ids};

/// The SQLSTATE of a unique violation: another writer stored this stream version first.
const UNIQUE_VIOLATION: &str = "23505";

/// Applies every migration in `migrations/` that this database has not run yet.
///
/// # Errors
///
/// Returns the migrator's error when a migration fails or an applied one was edited.
pub async fn migrate(pool: &PgPool) -> Result<(), MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}

/// One account's event stream in Postgres; see `app::EventStore`.
#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
    stream_id: String,
    runtime: Handle,
}

impl PgStore {
    /// A store for `stream_id` on `pool`, blocking on `runtime` for each call through the port.
    #[must_use]
    pub fn new(pool: PgPool, stream_id: impl Into<String>, runtime: Handle) -> Self {
        Self {
            pool,
            stream_id: stream_id.into(),
            runtime,
        }
    }

    /// Returns the stream's whole history, oldest event first.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Unreadable`] for an event this core cannot read, and
    /// [`StoreError::Unavailable`] when the database fails.
    pub async fn load_events(&self) -> Result<Vec<Event>, StoreError> {
        let rows = sqlx::query!(
            "SELECT event_type, event_version, payload FROM events
             WHERE stream_id = $1 ORDER BY stream_version",
            self.stream_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(unavailable)?;
        rows.into_iter()
            .map(|row| read_event(&row.event_type, row.event_version, row.payload))
            .collect()
    }

    /// Appends `events` if the stream still has `expected_len` events; see `app::EventStore`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Conflict`] when another writer appended first, and
    /// [`StoreError::Unavailable`] when the database fails.
    pub async fn append_events(
        &self,
        expected_len: usize,
        events: &[Event],
    ) -> Result<(), StoreError> {
        match self.try_append(expected_len, events).await {
            Err(sqlx::Error::Database(error))
                if error.code().as_deref() == Some(UNIQUE_VIOLATION) =>
            {
                Err(StoreError::Conflict {
                    expected: expected_len,
                    actual: self.length().await?,
                })
            }
            Err(error) => Err(unavailable(error)),
            Ok(Some(actual)) => Err(StoreError::Conflict {
                expected: expected_len,
                actual,
            }),
            Ok(None) => Ok(()),
        }
    }

    /// Inserts the events in one transaction; returns the actual length when it is not the
    /// expected one.
    async fn try_append(
        &self,
        expected_len: usize,
        events: &[Event],
    ) -> Result<Option<usize>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;
        let actual = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM events WHERE stream_id = $1"#,
            self.stream_id
        )
        .fetch_one(&mut *transaction)
        .await?;
        let actual = usize::try_from(actual).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
        if actual != expected_len {
            return Ok(Some(actual));
        }
        for (version, event) in (expected_len.saturating_add(1)..).zip(events) {
            let version = i64::try_from(version).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;
            let (event_type, event_version, payload) = encode_json(event);
            let event_version = i64::from(event_version);
            sqlx::query!(
                "INSERT INTO events (stream_id, stream_version, event_type, event_version, payload)
                 VALUES ($1, $2, $3, $4, $5)",
                self.stream_id,
                version,
                event_type,
                event_version,
                payload
            )
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(None)
    }

    async fn length(&self) -> Result<usize, StoreError> {
        let count = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM events WHERE stream_id = $1"#,
            self.stream_id
        )
        .fetch_one(&self.pool)
        .await
        .map_err(unavailable)?;
        usize::try_from(count).map_err(|e| StoreError::Unavailable(e.to_string()))
    }
}

impl EventStore for PgStore {
    fn load(&self) -> Result<Vec<Event>, StoreError> {
        self.runtime.block_on(self.load_events())
    }

    fn append(&mut self, expected_len: usize, events: &[Event]) -> Result<(), StoreError> {
        self.runtime
            .block_on(self.append_events(expected_len, events))
    }
}

/// Upcasts one stored row into a domain event.
fn read_event(event_type: &str, event_version: i64, payload: Value) -> Result<Event, StoreError> {
    let unreadable = || {
        StoreError::Unreadable(domain::UpcastError {
            event_type: event_type.to_owned(),
            event_version: u32::try_from(event_version).unwrap_or_default(),
        })
    };
    let version = u32::try_from(event_version).map_err(|_negative| unreadable())?;
    let Value::Object(fields) = payload else {
        return Err(unreadable());
    };
    decode(event_type, version, &fields).map_err(StoreError::Unreadable)
}

/// A database failure, as the port's error.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a `map_err` callback receives the error by value"
)]
fn unavailable(error: sqlx::Error) -> StoreError {
    StoreError::Unavailable(error.to_string())
}
