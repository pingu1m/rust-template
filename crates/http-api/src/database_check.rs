//! `ledger-http replay-check --database-url URL`: the replay check on every stream in Postgres.
//!
//! Each stream's events are upcast and folded from the initial state, its stored account summary
//! (if the projection has reached it) is compared with a fresh fold, and the spec's invariants are
//! re-checked with `domain::invariants::violated_invariants`, as the file mode in `cli` does.

use app::StoreError;
use cli::replay_check::Report;
use domain::invariants::violated_invariants;
use sqlx::PgPool;
use store_pg::{PgStore, load_summary, stream_ids};
use tokio::runtime::Handle;

/// One report per stream with events, named `stream <id>`.
///
/// # Errors
///
/// Returns [`StoreError::Unavailable`] when the streams can't be listed; a stream that can't be
/// read is a failed report, not an error.
pub async fn database_reports(pool: &PgPool) -> Result<Vec<Report>, StoreError> {
    let mut reports = Vec::new();
    for stream_id in stream_ids(pool).await? {
        let name = format!("stream {stream_id}");
        let store = PgStore::new(pool.clone(), stream_id.clone(), Handle::current());
        let checked = match store.load_events().await {
            Ok(log) => load_summary(pool, &stream_id).await.map(|summary| {
                let broken = violated_invariants(&log, summary.as_ref());
                Report::new(
                    name.clone(),
                    broken.into_iter().map(str::to_owned).collect(),
                )
            }),
            Err(error) => Err(error),
        };
        reports.push(checked.unwrap_or_else(|error| Report::new(name, vec![error.to_string()])));
    }
    Ok(reports)
}
