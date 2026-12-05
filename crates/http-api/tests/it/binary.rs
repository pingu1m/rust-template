//! The `ledger-http` binary: its subcommands, a real listening socket, and a clean stop on SIGTERM.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

use http_api::api::openapi_json;

fn ledger_http() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ledger-http"));
    command
        .env_remove("LEDGER_DATABASE_URL")
        .env_remove("OTEL_EXPORTER_OTLP_ENDPOINT");
    command
}

#[test]
fn openapi_prints_the_contract() {
    let output = ledger_http()
        .arg("openapi")
        .output()
        .expect("the binary runs");
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), openapi_json());
}

#[test]
fn an_unknown_command_line_exits_64_with_the_usage() {
    for arguments in [
        &["frobnicate"][..],
        &["replay-check"][..],
        &["serve", "extra"][..],
    ] {
        let output = ledger_http()
            .args(arguments)
            .output()
            .expect("the binary runs");
        assert_eq!(output.status.code(), Some(64), "{arguments:?}");
        assert!(String::from_utf8_lossy(&output.stderr).starts_with("usage: ledger-http"));
    }
}

#[test]
fn replay_check_reports_a_database_it_cannot_use() {
    let output = ledger_http()
        .args([
            "replay-check",
            "--database-url",
            "postgres://nobody@127.0.0.1:9/none?sslmode=bogus",
        ])
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("connect to the database"));
}

/// Reads the server's stderr until it says where it listens, and returns that address.
fn bound_address(server: &mut Child) -> String {
    let stderr = server.stderr.take().expect("stderr is piped");
    BufReader::new(stderr)
        .lines()
        .map_while(Result::ok)
        .find_map(|line| {
            line.strip_prefix("ledger-http: listening on ")
                .map(str::to_owned)
        })
        .expect("the server says where it listens")
}

/// The raw HTTP response to `GET path` from `address`.
fn get(address: &str, path: &str) -> String {
    let mut stream = TcpStream::connect(address).expect("the server accepts connections");
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .expect("the request is sent");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read");
    response
}

#[cfg(unix)]
#[test]
fn serve_answers_on_ledger_listen_and_stops_cleanly_on_sigterm() {
    let mut server = ledger_http()
        .arg("serve")
        .env("LEDGER_LISTEN", "127.0.0.1:0")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the server starts");
    let address = bound_address(&mut server);
    let response = get(&address, "/accounts/acct-1");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains(r#""status":"unopened""#), "{response}");
    // A server that stopped on its own after the first request refuses or drops this one.
    let second = get(&address, "/accounts/acct-1");
    assert!(second.starts_with("HTTP/1.1 200"), "{second}");
    let killed = Command::new("kill")
        .args(["-TERM", &server.id().to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
    let status = server.wait().expect("the server stops");
    assert!(status.success(), "{status:?}");
}
