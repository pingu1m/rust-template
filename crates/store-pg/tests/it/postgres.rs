//! The store laws, the simulation and the projection read rule against Postgres.
//!
//! Every test opens its own streams with unique names, so tests share one migrated database and
//! can run in parallel.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use app::EventStore;
use app::StoreError;
use domain::{AccountSummary, Amount, CommandId, Event};
use proptest::prelude::*;
use std::str::FromStr;

use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use sqlx::postgres::PgPoolOptions;
use store_laws::simulation::{check_interleaving, command_kinds, schedules};
use store_pg::{PROJECTIONS, PgStore, catch_up_summaries, load_summary, migrate, stream_ids};
use tokio::runtime::Runtime;

/// The simulation's cases against a real database; fewer than in memory, as each is many queries.
const SIMULATION_CASES: u32 = 64;

/// Hands out a number per stream, so names are unique within one test process.
static NEXT_STREAM: AtomicU64 = AtomicU64::new(0);

/// A runtime and a pool on the migrated database named by `DATABASE_URL`.
fn database() -> (Runtime, PgPool) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL names the test database");
    let runtime = Runtime::new().expect("a Tokio runtime starts");
    let pool = runtime.block_on(async {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .connect(&url)
            .await
            .expect("the database accepts connections");
        migrate(&pool).await.expect("the migrations apply");
        pool
    });
    (runtime, pool)
}

/// A stream name no other test or run uses.
fn unique_stream(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_nanos();
    let number = NEXT_STREAM.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{}-{nanos}-{number}", std::process::id())
}

fn store(runtime: &Runtime, pool: &PgPool, stream_id: &str) -> PgStore {
    PgStore::new(pool.clone(), stream_id, runtime.handle().clone())
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn the_postgres_store_obeys_the_store_laws() {
    let (runtime, pool) = database();
    let laws = store_laws::check_laws(|| store(&runtime, &pool, &unique_stream("laws")));
    assert_eq!(laws, Ok(()));
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn two_concurrent_appends_on_postgres_exactly_one_wins() {
    let (runtime, pool) = database();
    for _ in 0..20 {
        let stream = unique_stream("race");
        let result = store_laws::concurrent_appends_exactly_one_wins(
            store(&runtime, &pool, &stream),
            store(&runtime, &pool, &stream),
        );
        assert_eq!(result, Ok(()));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(SIMULATION_CASES))]

    /// `no-lost-commands` against Postgres: the in-memory simulation's interleavings, unchanged.
    #[test]
    #[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
    fn concurrent_clients_on_postgres_never_lose_or_duplicate_commands(
        first in command_kinds(),
        second in command_kinds(),
        schedule in schedules(),
    ) {
        let (runtime, pool) = database();
        let stream = unique_stream("simulation");
        check_interleaving(store(&runtime, &pool, &stream), first, second, &schedule)
            .map_err(TestCaseError::fail)?;
    }
}

fn opened(at: u64) -> Event {
    Event::Opened {
        at: CommandId::new(at),
    }
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn the_projection_never_skips_an_event_that_commits_late() {
    let (runtime, pool) = database();
    let (late, early) = (unique_stream("late"), unique_stream("early"));
    runtime.block_on(async {
        catch_up_summaries(&pool)
            .await
            .expect("an initial catch-up");
        // The late writer takes the lower position, then holds its transaction open.
        let mut open_transaction = pool.begin().await.expect("a transaction starts");
        sqlx::query(
            "INSERT INTO events (stream_id, stream_version, event_type, event_version, payload)
             VALUES ($1, 1, 'AccountOpened', 1, '{\"at\": 1}')",
        )
        .bind(&late)
        .execute(&mut *open_transaction)
        .await
        .expect("the late insert runs");
        store(&runtime, &pool, &early)
            .append_events(0, &[opened(1)])
            .await
            .expect("the early writer commits");
        catch_up_summaries(&pool)
            .await
            .expect("a catch-up while one writer is open");
        assert_eq!(
            load_summary(&pool, &early).await.expect("loads"),
            None,
            "the checkpoint must not pass a transaction that is still open"
        );
        open_transaction
            .commit()
            .await
            .expect("the late writer commits");
        catch_up_summaries(&pool)
            .await
            .expect("a catch-up after both commit");
        let projected = AccountSummary {
            position: 1,
            ..AccountSummary::default()
        };
        for stream in [&late, &early] {
            assert_eq!(
                load_summary(&pool, stream).await.expect("loads"),
                Some(projected)
            );
        }
    });
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn catching_up_twice_counts_nothing_twice() {
    let (runtime, pool) = database();
    let stream = unique_stream("twice");
    let mut account = store(&runtime, &pool, &stream);
    let deposit = Event::Deposited {
        at: CommandId::new(2),
        amount: Amount::new(u64::MAX),
    };
    account
        .append(0, &[opened(1), deposit])
        .expect("the events append");
    runtime.block_on(async {
        catch_up_summaries(&pool).await.expect("first catch-up");
        catch_up_summaries(&pool).await.expect("second catch-up");
        let summary = load_summary(&pool, &stream).await.expect("loads");
        assert_eq!(
            summary,
            Some(AccountSummary {
                position: 2,
                deposited: u128::from(u64::MAX),
                ..AccountSummary::default()
            })
        );
    });
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn the_migrations_build_the_schema_in_an_empty_database() {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL names the test database");
    let schema = unique_stream("schema").replace('-', "_");
    let (create, drop) = (
        format!("CREATE SCHEMA {schema}"),
        format!("DROP SCHEMA {schema} CASCADE"),
    );
    let runtime = Runtime::new().expect("a Tokio runtime starts");
    runtime.block_on(async {
        let admin = PgPool::connect(&url).await.expect("connects");
        sqlx::query(sqlx::AssertSqlSafe(create.as_str()))
            .execute(&admin)
            .await
            .expect("an empty schema");
        let in_schema = PgConnectOptions::from_str(&url)
            .expect("a valid URL")
            .options([("search_path", schema.as_str())]);
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(in_schema)
            .await
            .expect("connects to the empty schema");
        migrate(&pool).await.expect("the migrations apply");
        let checkpoints: Vec<String> =
            sqlx::query_scalar("SELECT name FROM projection_checkpoints ORDER BY name")
                .fetch_all(&pool)
                .await
                .expect("the projection tables exist");
        let mut projections: Vec<String> =
            PROJECTIONS.iter().map(|&name| name.to_owned()).collect();
        projections.sort();
        assert_eq!(
            checkpoints, projections,
            "every projection starts with exactly one checkpoint row"
        );
        pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(drop.as_str()))
            .execute(&admin)
            .await
            .expect("drops the schema");
    });
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn a_database_error_is_unavailable_not_a_conflict() {
    let (runtime, pool) = database();
    // Postgres text cannot hold a NUL byte, so every query on this stream fails.
    let broken = store(&runtime, &pool, "nul\0stream");
    let result = runtime.block_on(broken.append_events(0, &[opened(1)]));
    assert!(
        matches!(result, Err(StoreError::Unavailable(_))),
        "{result:?}"
    );
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn every_stream_with_events_is_listed() {
    let (runtime, pool) = database();
    let stream = unique_stream("listed");
    store(&runtime, &pool, &stream)
        .append(0, &[opened(1)])
        .expect("the event appends");
    let listed = runtime.block_on(stream_ids(&pool)).expect("lists");
    assert!(listed.contains(&stream), "{stream} missing from {listed:?}");
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn redelivered_events_count_nothing_twice() {
    let (runtime, pool) = database();
    let stream = unique_stream("redelivered");
    store(&runtime, &pool, &stream)
        .append(0, &[opened(1)])
        .expect("the event appends");
    runtime.block_on(async {
        catch_up_summaries(&pool).await.expect("first catch-up");
        let before = load_summary(&pool, &stream).await.expect("loads");
        sqlx::query(
            "UPDATE projection_checkpoints SET last_transaction_id = '0', last_position = 0
             WHERE name = 'account_summaries'",
        )
        .execute(&pool)
        .await
        .expect("the checkpoint rewinds");
        catch_up_summaries(&pool)
            .await
            .expect("catch-up over every event again");
        assert_eq!(load_summary(&pool, &stream).await.expect("loads"), before);
        assert_eq!(before.map(|summary| summary.position), Some(1));
    });
}

#[test]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
fn only_a_unique_violation_on_insert_is_a_conflict() {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL names the test database");
    let schema = unique_stream("refusing").replace('-', "_");
    let runtime = Runtime::new().expect("a Tokio runtime starts");
    let admin = runtime.block_on(async {
        let admin = PgPool::connect(&url).await.expect("connects");
        let create = format!("CREATE SCHEMA {schema}");
        sqlx::query(sqlx::AssertSqlSafe(create.as_str()))
            .execute(&admin)
            .await
            .expect("an empty schema");
        admin
    });
    let in_schema = PgConnectOptions::from_str(&url)
        .expect("a valid URL")
        .options([("search_path", schema.as_str())]);
    let pool = runtime.block_on(async {
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect_with(in_schema)
            .await
            .expect("connects to the schema");
        migrate(&pool).await.expect("the migrations apply");
        // The length check still works on this stream; only the insert fails, with 23514.
        sqlx::query("ALTER TABLE events ADD CONSTRAINT refused CHECK (stream_id <> 'refused')")
            .execute(&pool)
            .await
            .expect("a check constraint");
        pool
    });
    let refused = store(&runtime, &pool, "refused");
    let result = runtime.block_on(refused.append_events(0, &[opened(1)]));
    assert!(
        matches!(result, Err(StoreError::Unavailable(_))),
        "{result:?}"
    );
    runtime.block_on(async {
        pool.close().await;
        let drop = format!("DROP SCHEMA {schema} CASCADE");
        sqlx::query(sqlx::AssertSqlSafe(drop.as_str()))
            .execute(&admin)
            .await
            .expect("drops the schema");
    });
}
