//! The routes and `replay-check` over Postgres, each test in a fresh schema of its own, so its
//! deliberately unreadable rows never reach the CI job's `replay-check` of the shared database.

use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::StatusCode;
use http_api::api::{Stores, router};
use http_api::database_check::database_reports;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use store_pg::migrate;
use tokio::runtime::Handle;

use crate::{read, submit};

/// Runs `ledger-http replay-check` on the schema and returns whether it passed, and its output.
fn replay_check_binary(schema: &str) -> (bool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL names the test database");
    let separator = if url.contains('?') { '&' } else { '?' };
    let in_schema = format!("{url}{separator}options=-c%20search_path%3D{schema}");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ledger-http"))
        .args(["replay-check", "--database-url", &in_schema])
        .output()
        .expect("the binary runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.success(), text)
}

/// A pool on a new, migrated schema, and the admin pool that drops it afterwards.
async fn fresh_schema() -> (PgPool, PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL names the test database");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_nanos();
    let schema = format!("http_{}_{nanos}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connects");
    let create = format!("CREATE SCHEMA {schema}");
    sqlx::query(sqlx::AssertSqlSafe(create.as_str()))
        .execute(&admin)
        .await
        .expect("an empty schema");
    let in_schema = PgConnectOptions::from_str(&url)
        .expect("a valid URL")
        .options([("search_path", schema.as_str())]);
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect_with(in_schema)
        .await
        .expect("connects to the schema");
    migrate(&pool).await.expect("the migrations apply");
    (pool, admin, schema)
}

async fn drop_schema(pool: PgPool, admin: &PgPool, schema: &str) {
    pool.close().await;
    let drop = format!("DROP SCHEMA {schema} CASCADE");
    sqlx::query(sqlx::AssertSqlSafe(drop.as_str()))
        .execute(admin)
        .await
        .expect("drops the schema");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DATABASE_URL; run by the store-integration CI job"]
async fn the_routes_and_replay_check_work_over_postgres() {
    let (pool, admin, schema) = fresh_schema().await;
    let app = router(Stores::Postgres(pool.clone(), Handle::current()));
    submit(&app, "good", r#"{"id": 1, "command": "open"}"#).await;
    let deposited = submit(
        &app,
        "good",
        r#"{"id": 2, "command": "deposit", "amount": 7}"#,
    )
    .await;
    assert_eq!(deposited.0, StatusCode::OK, "{deposited:?}");
    let (status, view) = read(&app, "good").await;
    assert_eq!(
        (status, &view["balance"], &view["version"]),
        (StatusCode::OK, &7.into(), &2.into())
    );

    sqlx::query(
        "INSERT INTO events (stream_id, stream_version, event_type, event_version, payload)
         VALUES ('broken', 1, 'AccountOpened', 99, '{\"at\": 1}')",
    )
    .execute(&pool)
    .await
    .expect("a row from an unknown future version");
    let (status, error) = read(&app, "broken").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(error["code"], "unreadable-event");
    let (status, error) = submit(&app, "broken", r#"{"id": 2, "command": "close"}"#).await;
    assert_eq!(
        (status, &error["code"]),
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            &"unreadable-event".into()
        )
    );

    let reports = database_reports(&pool)
        .await
        .expect("the streams are listed");
    let verdicts: Vec<_> = reports
        .iter()
        .map(|report| (report.name.as_str(), report.problems.len()))
        .collect();
    assert_eq!(verdicts, [("stream broken", 1), ("stream good", 0)]);
    let (passed, text) = replay_check_binary(&schema);
    assert!(
        !passed && text.contains("stream broken: FAILED unreadable-event"),
        "{text}"
    );
    drop_schema(pool, &admin, &schema).await;
}
