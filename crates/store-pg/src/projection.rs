//! The `account_summaries` read model: caught up from the event log, checkpointed atomically.

use std::collections::BTreeMap;

use app::StoreError;
use domain::{AccountSummary, project};
use sqlx::{PgConnection, PgPool};

use crate::{read_event, unavailable};

/// The checkpoint row of the account summary projection, named after its table.
const SUMMARY_PROJECTION: &str = "account_summaries";

/// Every projection this crate keeps, by checkpoint name; the migrations seed one checkpoint row
/// for each.
pub const PROJECTIONS: &[&str] = &[SUMMARY_PROJECTION];

/// Every stream that has at least one event, in name order.
///
/// # Errors
///
/// Returns [`StoreError::Unavailable`] when the database fails.
pub async fn stream_ids(pool: &PgPool) -> Result<Vec<String>, StoreError> {
    sqlx::query_scalar!("SELECT DISTINCT stream_id FROM events ORDER BY stream_id")
        .fetch_all(pool)
        .await
        .map_err(unavailable)
}

/// The stored summary of one stream, or `None` when the projection has not reached it yet.
///
/// # Errors
///
/// Returns [`StoreError::Unavailable`] when the database fails or holds a malformed row.
pub async fn load_summary(
    pool: &PgPool,
    stream_id: &str,
) -> Result<Option<AccountSummary>, StoreError> {
    let mut connection = pool.acquire().await.map_err(unavailable)?;
    summary_on(&mut connection, stream_id).await
}

async fn summary_on(
    connection: &mut PgConnection,
    stream_id: &str,
) -> Result<Option<AccountSummary>, StoreError> {
    let row = sqlx::query!(
        r#"SELECT position, deposited::text AS "deposited!", withdrawn::text AS "withdrawn!", closed
           FROM account_summaries WHERE stream_id = $1"#,
        stream_id
    )
    .fetch_optional(connection)
    .await
    .map_err(unavailable)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let malformed =
        |what: &str| StoreError::Unavailable(format!("account_summaries {stream_id}: bad {what}"));
    Ok(Some(AccountSummary {
        position: u64::try_from(row.position).map_err(|_negative| malformed("position"))?,
        deposited: row
            .deposited
            .parse()
            .map_err(|_parse| malformed("deposited"))?,
        withdrawn: row
            .withdrawn
            .parse()
            .map_err(|_parse| malformed("withdrawn"))?,
        closed: row.closed,
    }))
}

/// Folds every event committed since the checkpoint into `account_summaries`.
///
/// The summaries and the checkpoint change in one transaction, and an event at or below a
/// summary's position is skipped, so running this twice, or after a crash, counts nothing twice.
/// Returns how many events were folded.
///
/// # Errors
///
/// Returns [`StoreError::Unreadable`] for an event this core cannot read (nothing is written), and
/// [`StoreError::Unavailable`] when the database fails.
pub async fn catch_up_summaries(pool: &PgPool) -> Result<u64, StoreError> {
    let mut transaction = pool.begin().await.map_err(unavailable)?;
    sqlx::query!(
        "SELECT 1 AS locked FROM projection_checkpoints WHERE name = $1 FOR UPDATE",
        SUMMARY_PROJECTION
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(unavailable)?;
    let rows = sqlx::query!(
        r#"SELECT e.transaction_id::text AS "transaction_id!", e.global_position, e.stream_id,
                  e.stream_version, e.event_type, e.event_version, e.payload
           FROM events e JOIN projection_checkpoints c ON c.name = $1
           WHERE (e.transaction_id, e.global_position) > (c.last_transaction_id, c.last_position)
             AND e.transaction_id < pg_snapshot_xmin(pg_current_snapshot())
           ORDER BY e.transaction_id, e.global_position"#,
        SUMMARY_PROJECTION
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(unavailable)?;
    let mut summaries: BTreeMap<String, AccountSummary> = BTreeMap::new();
    let mut folded: u64 = 0;
    for row in &rows {
        let known = match summaries.get(&row.stream_id) {
            Some(cached) => Some(*cached),
            None => summary_on(&mut transaction, &row.stream_id).await?,
        };
        let mut current = known.unwrap_or_default();
        if u64::try_from(row.stream_version).is_ok_and(|version| version > current.position) {
            let event = read_event(&row.event_type, row.event_version, row.payload.clone())?;
            current = project(current, &event);
            folded = folded.saturating_add(1);
        }
        summaries.insert(row.stream_id.clone(), current);
    }
    for (stream_id, current) in &summaries {
        save_summary(&mut transaction, stream_id, current).await?;
    }
    if let Some(last) = rows.last() {
        sqlx::query!(
            "UPDATE projection_checkpoints
             SET last_transaction_id = $1::text::xid8, last_position = $2 WHERE name = $3",
            last.transaction_id,
            last.global_position,
            SUMMARY_PROJECTION
        )
        .execute(&mut *transaction)
        .await
        .map_err(unavailable)?;
    }
    transaction.commit().await.map_err(unavailable)?;
    Ok(folded)
}

async fn save_summary(
    connection: &mut PgConnection,
    stream_id: &str,
    current: &AccountSummary,
) -> Result<(), StoreError> {
    let position =
        i64::try_from(current.position).map_err(|e| StoreError::Unavailable(e.to_string()))?;
    sqlx::query!(
        "INSERT INTO account_summaries (stream_id, position, deposited, withdrawn, closed)
         VALUES ($1, $2, $3::text::numeric, $4::text::numeric, $5)
         ON CONFLICT (stream_id) DO UPDATE SET position = EXCLUDED.position,
           deposited = EXCLUDED.deposited, withdrawn = EXCLUDED.withdrawn, closed = EXCLUDED.closed",
        stream_id,
        position,
        current.deposited.to_string(),
        current.withdrawn.to_string(),
        current.closed
    )
    .execute(connection)
    .await
    .map_err(unavailable)?;
    Ok(())
}
