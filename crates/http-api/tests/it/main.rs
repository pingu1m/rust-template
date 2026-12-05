//! Integration tests for the HTTP shell: one test binary per crate, to keep link times short.
//!
//! - `binary`: the `ledger-http` subcommands, serving on a socket and stopping on SIGTERM.
//! - `contract`: the committed API document is the one the service generates.
//! - `error_codes`: the error-code table in `docs/operations.md` matches the code.
//! - `routes`: both endpoints over the in-memory stores, status codes and error codes included.
//! - `postgres`: the same routes and `replay-check` over a Postgres store (ignored without one).

#![expect(clippy::expect_used, reason = "test helpers state expectations")]

mod binary;
mod contract;
mod error_codes;
mod postgres;
mod routes;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// Sends one request to `app` and returns the status and the JSON body.
async fn call(app: &Router, method: Method, uri: &str, body: Option<&str>) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |text| Body::from(text.to_owned())))
        .expect("a valid request");
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("the router answers");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("the body is readable")
        .to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

/// Posts a command to an account.
async fn submit(app: &Router, account: &str, body: &str) -> (StatusCode, Value) {
    let uri = format!("/accounts/{account}/commands");
    call(app, Method::POST, &uri, Some(body)).await
}

/// Reads an account.
async fn read(app: &Router, account: &str) -> (StatusCode, Value) {
    call(app, Method::GET, &format!("/accounts/{account}"), None).await
}
