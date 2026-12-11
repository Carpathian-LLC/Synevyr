//! Conformance: the handshake and the JSON-RPC errors every method shares.

#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::time::Duration;

use serde_json::{Value, json};
use synevyr_protocol::methods::Wire;
use synevyr_protocol::{ErrorCode, Message, Response, message::Outcome};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, WORKSPACE, make_workspace};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// A reply far larger than any socket buffer, so a client that stops reading blocks the writes.
const PIECES: usize = 64;
const PIECE_BYTES: usize = 64 * 1024;
/// Far longer than a clean stop takes; reached only when the daemon hangs.
const STOP_LIMIT: Duration = Duration::from_secs(10);

/// A connection that sends exact bytes, for messages the typed client would never send.
struct Raw(BufReader<UnixStream>);

impl Raw {
    async fn open(daemon: &TestDaemon) -> Self {
        Self(BufReader::new(UnixStream::connect(daemon.home().endpoint().unwrap()).await.unwrap()))
    }

    async fn exchange(&mut self, line: &str) -> Response {
        self.0.get_mut().write_all(format!("{line}\n").as_bytes()).await.unwrap();
        let mut answer = String::new();
        self.0.read_line(&mut answer).await.unwrap();
        match Message::parse(&answer).unwrap() {
            Message::Response(response) => response,
            other @ (Message::Request(_) | Message::Notification(_)) => {
                panic!("expected a response, got {other:?}")
            }
        }
    }

    async fn negotiated(daemon: &TestDaemon) -> Self {
        let mut raw = Self::open(daemon).await;
        let versions = [synevyr_protocol::version::CURRENT];
        let hello = json!({"jsonrpc": "2.0", "id": 0, "method": "protocol.version",
                           "params": {"client": "raw/1", "versions": versions}});
        assert!(matches!(raw.exchange(&hello.to_string()).await.outcome, Outcome::Result(_)));
        raw
    }
}

fn code(response: &Response) -> ErrorCode {
    match &response.outcome {
        Outcome::Error(error) => error.code,
        Outcome::Result(value) => panic!("expected an error, got {value}"),
    }
}

fn request(id: u64, method: &str, params: &Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

#[tokio::test]
async fn protocol_version_agrees_and_reports_the_daemon_release() {
    let daemon = TestDaemon::start().await.unwrap();
    let client = daemon.client().await.unwrap();
    assert_eq!(client.version().version, synevyr_protocol::version::CURRENT);
    assert_eq!(client.version().daemon, synevyr_daemon::VERSION);
}

#[tokio::test]
async fn protocol_version_from_a_protocol_one_client_is_refused_with_the_supported_list() {
    // Protocol 1 shipped in no release, so 2.0 drops it rather than serving it a cycle longer.
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::open(&daemon).await;
    let params = json!({"client": "old/1", "versions": [{"major": 1, "minor": 6}]});
    let response = raw.exchange(&request(1, "protocol.version", &params)).await;
    assert_eq!(code(&response), ErrorCode::VERSION_UNSUPPORTED);
    let Outcome::Error(error) = response.outcome else { unreachable!() };
    let supported = json!({"supported": synevyr_protocol::version::SUPPORTED});
    assert_eq!(error.data, Some(supported));
}

#[tokio::test]
async fn any_method_before_protocol_version_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::open(&daemon).await;
    let response = raw.exchange(&request(1, "daemon.status", &json!({}))).await;
    assert_eq!(code(&response), ErrorCode::NOT_NEGOTIATED);
    assert_eq!(response.id, Some(synevyr_protocol::RequestId::Number(1)));
}

#[tokio::test]
async fn text_that_is_not_json_is_a_parse_error_with_no_id() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::negotiated(&daemon).await;
    let response = raw.exchange("this is not json").await;
    assert_eq!(code(&response), ErrorCode::PARSE_ERROR);
    assert_eq!(response.id, None);
}

#[tokio::test]
async fn json_that_is_not_a_request_is_an_invalid_request() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::negotiated(&daemon).await;
    assert_eq!(code(&raw.exchange(r#"{"hello": "world"}"#).await), ErrorCode::INVALID_REQUEST);
}

#[tokio::test]
async fn unknown_method_is_method_not_found() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::negotiated(&daemon).await;
    let response = raw.exchange(&request(2, "router.teleport", &json!({}))).await;
    assert_eq!(code(&response), ErrorCode::METHOD_NOT_FOUND);
}

#[tokio::test]
async fn wrong_params_are_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::negotiated(&daemon).await;
    let response = raw.exchange(&request(3, "session.complete", &json!({"messages": 5}))).await;
    assert_eq!(code(&response), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn session_complete_empty_conversation_points_at_the_messages() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut raw = Raw::negotiated(&daemon).await;
    let response = raw.exchange(&request(3, "session.complete", &json!({"messages": []}))).await;
    let Outcome::Error(error) = response.outcome else { panic!("expected an error") };
    assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, Some("/messages")));
}

#[tokio::test]
async fn shutdown_with_a_client_that_stopped_reading_still_stops() {
    let daemon = TestDaemon::start().await.unwrap();
    let pieces = vec!["x".repeat(PIECE_BYTES); PIECES];
    let fake = FakeProvider::start(Wire::OpenAi, &["m"], Reply::Text(pieces)).await.unwrap();
    fake.add_to(&mut daemon.client().await.unwrap()).await.unwrap();
    let mut raw = Raw::negotiated(&daemon).await;
    let ask = json!({"messages": [{"role": "user", "content": "hi"}]});
    let line = format!("{}\n", request(1, "session.complete", &ask));
    raw.0.get_mut().write_all(line.as_bytes()).await.unwrap();
    let mut first_delta = String::new();
    raw.0.read_line(&mut first_delta).await.unwrap();
    let stopped = tokio::time::timeout(STOP_LIMIT, daemon.stop()).await;
    assert!(stopped.is_ok(), "the daemon waited on a client that never reads");
}

#[tokio::test]
async fn daemon_status_reports_version_and_provider_count() {
    let daemon = TestDaemon::start().await.unwrap();
    let status = daemon.client().await.unwrap().status().await.unwrap();
    assert_eq!(status.daemon, synevyr_daemon::VERSION);
    assert_eq!(status.providers, 0);
}

#[tokio::test]
async fn playbook_methods_before_protocol_version_are_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let before = daemon.client().await.unwrap().playbooks().await.unwrap().playbooks;
    let mut raw = Raw::open(&daemon).await;
    let calls = [
        ("playbook.list", json!({})),
        ("playbook.save", json!({"name": "Analyst", "instructions": "Show your working."})),
        ("playbook.remove", json!({"name": "Writer"})),
    ];
    for (id, (method, params)) in (1..).zip(calls) {
        let response = raw.exchange(&request(id, method, &params)).await;
        assert_eq!(code(&response), ErrorCode::NOT_NEGOTIATED, "{method}");
    }
    let listed = daemon.client().await.unwrap().playbooks().await.unwrap().playbooks;
    assert_eq!(listed, before, "a refused call changed the playbooks");
}

#[tokio::test]
async fn workspace_methods_before_protocol_version_are_refused_and_delete_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let kept = daemon.home().workspaces().join(WORKSPACE.to_string()).join("kept.txt");
    std::fs::write(&kept, "kept").unwrap();
    let mut raw = Raw::open(&daemon).await;
    let calls = [
        ("workspace.create", json!({"name": "Other"})),
        ("workspace.list", json!({})),
        ("workspace.rename", json!({"workspace": WORKSPACE, "name": "Other"})),
        ("workspace.remove", json!({"workspace": WORKSPACE})),
        ("workspace.files", json!({"workspace": WORKSPACE})),
        ("workspace.read", json!({"workspace": WORKSPACE, "path": "kept.txt"})),
        ("workspace.save", json!({"workspace": WORKSPACE, "path": "kept.txt", "text": "gone"})),
        ("workspace.make", json!({"workspace": WORKSPACE, "path": "made", "folder": true})),
        ("workspace.move", json!({"workspace": WORKSPACE, "path": "kept.txt", "to": "moved.txt"})),
        ("workspace.delete", json!({"workspace": WORKSPACE, "path": "kept.txt"})),
        ("workspace.clear", json!({"workspace": WORKSPACE})),
    ];
    for (id, (method, params)) in (1..).zip(calls) {
        let response = raw.exchange(&request(id, method, &params)).await;
        assert_eq!(code(&response), ErrorCode::NOT_NEGOTIATED, "{method}");
    }
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept", "a refused call changed a file");
    assert!(!kept.with_file_name("made").exists(), "a refused call made a folder");
    let listed = daemon.client().await.unwrap().workspaces().await.unwrap().workspaces;
    let names: Vec<&str> = listed.iter().map(|info| info.name.as_str()).collect();
    assert_eq!(names, ["Project"], "a refused call changed the workspaces");
}
