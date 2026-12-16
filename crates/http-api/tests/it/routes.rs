use axum::http::{Method, StatusCode};
use http_api::api::{Stores, VersionView, router, versioned_router};
use serde_json::json;

use crate::{call, read, submit};

#[tokio::test]
async fn commands_change_the_account_and_a_retry_is_a_no_op() {
    let app = router(Stores::in_memory());
    let opened = submit(&app, "acct-1", r#"{"id": 1, "command": "open"}"#).await;
    assert_eq!(
        opened,
        (
            StatusCode::OK,
            json!({"command_id": 1, "outcome": "opened"})
        )
    );
    let deposit = r#"{"id": 2, "command": "deposit", "amount": 100}"#;
    let deposited = submit(&app, "acct-1", deposit).await;
    assert_eq!(deposited.1["outcome"], "deposited 100");
    let retried = submit(&app, "acct-1", deposit).await;
    assert_eq!(
        retried,
        (StatusCode::OK, json!({"command_id": 2, "outcome": "no-op"}))
    );
    let withdrew = submit(
        &app,
        "acct-1",
        r#"{"id": 3, "command": "withdraw", "amount": 40}"#,
    )
    .await;
    assert_eq!(withdrew.1["outcome"], "withdrew 40");
    assert_eq!(
        read(&app, "acct-1").await,
        (
            StatusCode::OK,
            json!({"account_id": "acct-1", "status": "open", "balance": 60, "version": 3})
        )
    );
}

#[tokio::test]
async fn an_unknown_account_reads_as_unopened_and_a_closed_one_as_closed() {
    let app = router(Stores::in_memory());
    assert_eq!(
        read(&app, "nobody").await,
        (
            StatusCode::OK,
            json!({"account_id": "nobody", "status": "unopened", "balance": 0, "version": 0})
        )
    );
    submit(&app, "gone", r#"{"id": 1, "command": "open"}"#).await;
    let closed = submit(&app, "gone", r#"{"id": 2, "command": "close"}"#).await;
    assert_eq!(closed.1["outcome"], "closed");
    assert_eq!(read(&app, "gone").await.1["status"], "closed");
}

#[tokio::test]
async fn the_core_s_refusal_is_422_with_its_code() {
    let app = router(Stores::in_memory());
    let (status, body) = submit(
        &app,
        "acct",
        r#"{"id": 1, "command": "withdraw", "amount": 5}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "not-open");
    submit(&app, "acct", r#"{"id": 2, "command": "open"}"#).await;
    let (status, body) = submit(
        &app,
        "acct",
        r#"{"id": 3, "command": "withdraw", "amount": 5}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "insufficient-funds");
    assert_eq!(
        body["message"],
        "insufficient funds: balance 0, requested 5"
    );
}

#[tokio::test]
async fn a_malformed_request_is_400_invalid_request() {
    let app = router(Stores::in_memory());
    let bodies = [
        r#"{"id": 1, "command": "open", "amount": 5}"#,
        r#"{"id": 1, "command": "deposit"}"#,
        r#"{"id": 1, "command": "withdraw"}"#,
        r#"{"id": 1, "command": "close", "amount": 0}"#,
        r#"{"id": -1, "command": "open"}"#,
        r#"{"id": 1, "command": "freeze"}"#,
        r#"{"id": 1, "command": "open", "extra": true}"#,
        r#"{"command": "open"}"#,
        "not json",
    ];
    for body in bodies {
        let (status, error) = submit(&app, "acct", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(error["code"], "invalid-request", "{body}");
    }
    let (_, error) = submit(&app, "acct", r#"{"id": 1, "command": "deposit"}"#).await;
    assert_eq!(error["message"], "`amount` is wrong for `deposit`");
}

#[tokio::test]
async fn an_account_id_outside_the_pattern_is_400() {
    let app = router(Stores::in_memory());
    let longest = "a".repeat(64);
    assert_eq!(read(&app, &longest).await.0, StatusCode::OK);
    assert_eq!(read(&app, "Az09_-").await.0, StatusCode::OK);
    let too_long = "a".repeat(65);
    for account in [too_long.as_str(), "a.b", "a%20b", "na%C3%AFve"] {
        let (status, error) = read(&app, account).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{account}");
        assert_eq!(error["code"], "invalid-request", "{account}");
        let (status, _) = submit(&app, account, r#"{"id": 1, "command": "open"}"#).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{account}");
    }
}

#[tokio::test]
async fn version_reports_the_build_deploy_named() {
    let unknown = router(Stores::in_memory());
    assert_eq!(
        call(&unknown, Method::GET, "/version", None).await,
        (StatusCode::OK, json!({"commit": "unknown", "tag": ""}))
    );
    let build = VersionView::new(Some("a".repeat(40)), Some("v1.2.3".to_owned()));
    let deployed = versioned_router(Stores::in_memory(), build);
    assert_eq!(
        call(&deployed, Method::GET, "/version", None).await,
        (
            StatusCode::OK,
            json!({"commit": "a".repeat(40), "tag": "v1.2.3"})
        )
    );
    assert_eq!(
        VersionView::new(Some(String::new()), None),
        VersionView::new(None, None)
    );
}
