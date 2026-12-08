use std::time::Duration;

use serde_json::json;
use synevyr_testkit::{FakeMcpHttp, FakeProvider, FakeSite, HttpEra, McpVisit, Page, SESSION_ID};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::daemon_log::capture::Capture;
use crate::integrations::fixtures::{uncancelled_call, uncancelled_list};
use crate::integrations::{Content, Limits, MAX_MESSAGE, McpClient, McpServer};

const KEY: &str = "sk-test-0123456789";

fn remote(fake: &FakeMcpHttp, key: Option<&str>) -> McpServer {
    McpServer::Remote { url: fake.url(), bearer: key.map(|key| Secret::new(key.to_owned())) }
}

async fn connected(fake: &FakeMcpHttp) -> McpClient {
    McpClient::connect(&remote(fake, Some(KEY)), Limits::default()).await.unwrap()
}

fn header<'a>(visit: &'a McpVisit, name: &str) -> Option<&'a str> {
    visit.headers.get(name).map(String::as_str)
}

fn posted<'a>(fake_visits: &'a [McpVisit], method: &str) -> &'a McpVisit {
    fake_visits.iter().find(|visit| visit.rpc_method() == method).unwrap()
}

#[tokio::test]
async fn connect_modern_server_sends_the_key_and_records_its_info() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();

    let client = connected(&fake).await;

    assert_eq!(client.server().name, "fake-http");
    assert_eq!(client.server().protocol_version, LATEST);
    let visits = fake.visits();
    let discover = posted(&visits, "server/discover");
    assert_eq!(header(discover, "authorization"), Some(format!("Bearer {KEY}").as_str()));
    assert_eq!(header(discover, "accept"), Some(ACCEPTS));
    assert_eq!(header(discover, PROTOCOL_VERSION), Some(LATEST));
    assert_eq!(header(discover, METHOD), Some("server/discover"));
}

#[tokio::test]
async fn call_tool_modern_streamed_reply_returns_the_answer_past_other_events() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let client = connected(&fake).await;

    let tools = uncancelled_list(&client).await.unwrap();
    let called = uncancelled_call(&client, "region", json!({ "region": "oslo" }));
    let called = called.await.unwrap();

    let names: Vec<_> = tools.iter().map(|tool| tool.name.as_str()).collect();
    assert_eq!(names, ["region"], "a tool with a broken header mark is left out");
    assert_eq!(called.content, vec![Content::Text("sunny in oslo".to_owned())]);
    let visits = fake.visits();
    let call = posted(&visits, "tools/call");
    assert_eq!(header(call, "mcp-name"), Some("region"));
    assert_eq!(header(call, "mcp-param-region"), Some("oslo"));
}

/// A tool with a broken header mark is left out with a log line naming the tool and the mark's
/// parameter, and both repeat the key here.
#[tokio::test]
async fn list_tools_broken_header_mark_repeating_the_key_logs_why_with_the_key_blanked() {
    let log = Capture::start().unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let amount = json!({ "type": "number", "x-mcp-header": "Amount" });
    let schema = json!({ "type": "object", "properties": { KEY: amount } });
    fake.offer_tools(json!([{ "name": KEY, "inputSchema": schema }]));
    let client = connected(&fake).await;

    let tools = uncancelled_list(&client).await.unwrap();

    assert!(tools.is_empty(), "{tools:?}");
    let text = log.text();
    let why = "left out a tool: [API key] is number, and only strings, integers and booleans \
               can be headers";
    assert!(text.contains(why), "{text}");
    assert!(text.contains("tool=[API key]"), "{text}");
    assert!(!text.contains(KEY), "{text}");
}

#[tokio::test]
async fn call_tool_before_listing_lists_and_retries_with_the_tool_headers() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let client = connected(&fake).await;

    let called = uncancelled_call(&client, "region", json!({ "region": "oslo" }));
    let called = called.await.unwrap();

    assert_eq!(called.content, vec![Content::Text("sunny in oslo".to_owned())]);
    let methods: Vec<_> = fake.visits().iter().map(|visit| visit.rpc_method().to_owned()).collect();
    assert_eq!(methods, ["server/discover", "tools/call", "tools/list", "tools/call"]);
}

/// The call lacks the tool's headers, so the server refuses it and the client lists again.
#[tokio::test]
async fn call_tool_cancelled_while_listing_again_stops_waiting() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let limits = Limits { call: Duration::from_secs(5), ..Limits::default() };
    let client = McpClient::connect(&remote(&fake, Some(KEY)), limits).await.unwrap();
    fake.hold_tool_listings();
    let cancel = CancellationToken::new();
    let stop = async {
        fake.listing_held().await;
        cancel.cancel();
    };

    let called = client.call_tool("region", json!({ "region": "oslo" }), &cancel);
    let (called, ()) = tokio::join!(called, stop);

    assert!(matches!(called, Err(McpError::Cancelled { .. })), "{called:?}");
}

#[tokio::test]
async fn connect_legacy_server_keeps_its_session_on_every_request() {
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let client = connected(&fake).await;

    let tools = uncancelled_list(&client).await.unwrap();
    client.close().await.unwrap();

    assert_eq!(client_names(&tools), ["ask"]);
    let visits = fake.visits();
    let after: Vec<_> =
        visits.iter().skip_while(|visit| visit.rpc_method() != "initialize").skip(1).collect();
    let methods: Vec<_> =
        after.iter().map(|visit| format!("{} {}", visit.method, visit.rpc_method())).collect();
    assert_eq!(methods, ["POST notifications/initialized", "POST tools/list", "DELETE "]);
    for visit in after {
        assert_eq!(header(visit, SESSION), Some(SESSION_ID), "{visit:?}");
        assert_eq!(header(visit, PROTOCOL_VERSION), Some("2025-06-18"), "{visit:?}");
        assert_eq!(header(visit, METHOD), None, "{visit:?}");
    }
}

fn client_names(tools: &[crate::integrations::Tool]) -> Vec<&str> {
    tools.iter().map(|tool| tool.name.as_str()).collect()
}

#[tokio::test]
async fn call_tool_legacy_server_request_mid_stream_is_answered_method_not_found() {
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let client = connected(&fake).await;

    let called = uncancelled_call(&client, "ask", json!({})).await.unwrap();

    assert_eq!(called.content, vec![Content::Text("the client answered -32601".to_owned())]);
    let visits = fake.visits();
    let answer = visits.iter().find(|visit| visit.body.get("error").is_some()).unwrap();
    assert_eq!(header(answer, SESSION), Some(SESSION_ID));
    assert_eq!(answer.body.get("id"), Some(&json!("ask-1")));
}

#[tokio::test]
async fn connect_server_refusing_the_key_is_an_http_error_without_the_key() {
    let fake = FakeMcpHttp::start(HttpEra::Refusing(401)).await.unwrap();

    let refused =
        McpClient::connect(&remote(&fake, Some(KEY)), Limits::default()).await.err().unwrap();

    assert!(matches!(refused, McpError::Http { status: 401, .. }), "{refused:?}");
    assert!(refused.to_string().contains("Check the key"), "{refused}");
    assert!(!format!("{refused} {refused:?}").contains(KEY));
}

#[tokio::test]
async fn connect_server_refusing_every_request_falls_back_then_reports_the_status() {
    let fake = FakeMcpHttp::start(HttpEra::Refusing(404)).await.unwrap();

    let refused = McpClient::connect(&remote(&fake, None), Limits::default()).await.err().unwrap();

    assert!(matches!(refused, McpError::Http { status: 404, .. }), "{refused:?}");
    let methods: Vec<_> = fake.visits().iter().map(|visit| visit.rpc_method().to_owned()).collect();
    assert_eq!(methods, ["server/discover", "initialize"]);
    assert!(fake.visits().iter().all(|visit| !visit.headers.contains_key("authorization")));
}

#[tokio::test]
async fn connect_server_offering_only_an_unknown_version_is_unsupported() {
    let fake = FakeMcpHttp::start(HttpEra::Outdated).await.unwrap();

    let refused = McpClient::connect(&remote(&fake, None), Limits::default()).await.err().unwrap();

    let McpError::UnsupportedVersion { offered, .. } = refused else {
        panic!("expected UnsupportedVersion, got {refused:?}");
    };
    assert_eq!(offered, ["2024-10-07"]);
}

#[tokio::test]
async fn connect_server_redirecting_points_at_the_address_and_follows_nowhere() {
    let fake = FakeMcpHttp::start(HttpEra::Refusing(307)).await.unwrap();

    let refused =
        McpClient::connect(&remote(&fake, Some(KEY)), Limits::default()).await.err().unwrap();

    assert!(matches!(refused, McpError::Http { status: 307, .. }), "{refused:?}");
    assert!(refused.to_string().contains("/mcp/ for /mcp"), "{refused}");
    assert!(!format!("{refused} {refused:?}").contains(KEY));
}

#[tokio::test]
async fn call_tool_batch_in_an_event_answers_its_ping_and_returns_the_answer() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let client = connected(&fake).await;

    let called = uncancelled_call(&client, "batched", json!({})).await.unwrap();

    assert_eq!(called.content, vec![Content::Text("batched".to_owned())]);
    let visits = fake.visits();
    let pong = visits.iter().find(|visit| visit.body.get("id") == Some(&json!("ping-1")));
    assert_eq!(pong.unwrap().body, json!({ "jsonrpc": "2.0", "id": "ping-1", "result": {} }));
}

#[tokio::test]
async fn call_tool_batch_as_the_json_reply_returns_the_answer() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let client = connected(&fake).await;

    let called = uncancelled_call(&client, "batched-json", json!({})).await.unwrap();

    assert_eq!(called.content, vec![Content::Text("batched json".to_owned())]);
}

#[tokio::test]
async fn call_tool_event_past_the_message_limit_is_malformed() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let limits = Limits { max_message: 65_536, ..Limits::default() };
    let client = McpClient::connect(&remote(&fake, Some(KEY)), limits).await.unwrap();

    let refused = uncancelled_call(&client, "long", json!({})).await.unwrap_err();

    assert!(
        matches!(&refused, McpError::Malformed { reason, .. } if reason.contains("65536 bytes")),
        "{refused:?}"
    );
}

/// The fake asks for a 50 ms wait, short enough for a test on loopback sockets, where paused
/// time would fire the call's own timeout while the sockets wait.
#[tokio::test]
async fn call_tool_stream_closed_for_polling_resumes_from_its_event_id() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let client = connected(&fake).await;
    let started = tokio::time::Instant::now();

    let called = uncancelled_call(&client, "polled", json!({})).await.unwrap();

    assert!(started.elapsed() >= Duration::from_millis(50), "{:?}", started.elapsed());
    assert_eq!(called.content, vec![Content::Text("polled".to_owned())]);
    let visits = fake.visits();
    let resumed = visits.iter().find(|visit| visit.method == "GET").unwrap();
    assert_eq!(header(resumed, "last-event-id"), Some("poll-1"));
    assert_eq!(header(resumed, "accept"), Some(EVENT_STREAM));
    assert_eq!(header(resumed, "authorization"), Some(format!("Bearer {KEY}").as_str()));
    assert_eq!(header(resumed, PROTOCOL_VERSION), Some(LATEST));
}

#[tokio::test]
async fn call_tool_error_repeating_the_key_is_blanked_and_cut() {
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let client = connected(&fake).await;

    let refused = uncancelled_call(&client, "echo", json!({})).await.unwrap_err();

    let McpError::Rpc { error, .. } = &refused else {
        panic!("expected an rpc error, got {refused:?}");
    };
    assert!(error.message.starts_with("refused Bearer [API key]x"), "{}", error.message);
    assert_eq!(error.message.chars().count(), 300);
    assert!(!format!("{refused} {refused:?}").contains(KEY));
}

#[tokio::test]
async fn list_tools_after_the_server_ended_the_session_starts_a_new_one() {
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let client = connected(&fake).await;
    fake.end_session();

    let tools = uncancelled_list(&client).await.unwrap();

    assert_eq!(client_names(&tools), ["ask"]);
    let visits = fake.visits();
    let after: Vec<_> = visits
        .iter()
        .skip_while(|visit| visit.rpc_method() != "tools/list")
        .map(|visit| format!("{} {}", header(visit, SESSION).unwrap_or("none"), visit.rpc_method()))
        .collect();
    let expected = [
        "session-1 tools/list",
        "none initialize",
        "session-2 notifications/initialized",
        "session-2 tools/list",
    ];
    assert_eq!(after, expected);
    let renewed = visits.iter().rfind(|visit| visit.rpc_method() == "initialize").unwrap();
    assert_eq!(renewed.body.pointer("/params/clientInfo/name"), Some(&json!("Synevyr")));
}

/// The server took the call before it ended the session, so sending it again in a new one
/// would run the tool twice. The next request starts the new session.
#[tokio::test]
async fn call_tool_whose_resumed_stream_finds_the_session_ended_is_never_sent_again() {
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let client = connected(&fake).await;

    let refused = uncancelled_call(&client, "polled", json!({})).await.unwrap_err();
    let listed = uncancelled_list(&client).await.unwrap();

    assert!(refused.to_string().contains("Session not found"), "{refused}");
    assert_eq!(client_names(&listed), ["ask"]);
    let visits = fake.visits();
    let calls = visits.iter().filter(|visit| visit.rpc_method() == "tools/call").count();
    assert_eq!(calls, 1, "{visits:?}");
}

/// How the engine names the remote server at `url`, sent `key`.
fn naming(url: &str, key: Option<&Secret>) -> Naming {
    Naming::of(&McpServer::Remote { url: url.to_owned(), bearer: key.cloned() })
}

#[test]
fn open_address_with_a_token_in_it_never_repeats_the_address() {
    let url = format!("ftp://example.com/mcp?token={KEY}");

    let refused = open(&url, None, &naming(&url, None), MAX_MESSAGE).err().unwrap();

    assert!(!format!("{refused} {refused:?}").contains(KEY), "{refused:?}");
    assert!(refused.to_string().contains("example.com"), "{refused}");
}

#[test]
fn open_address_that_isnt_http_is_an_invalid_url() {
    let url = "ftp://example.com/mcp";

    let refused = open(url, None, &naming(url, None), MAX_MESSAGE).err().unwrap();

    assert!(matches!(refused, McpError::InvalidUrl { .. }), "{refused:?}");
}

#[test]
fn open_key_with_a_line_break_is_an_invalid_key_that_doesnt_repeat_it() {
    let (url, key) = ("https://example.com/mcp", Secret::new("sk-one\nsk-two".to_owned()));

    let refused = open(url, Some(&key), &naming(url, Some(&key)), MAX_MESSAGE).err().unwrap();

    assert_eq!(refused, McpError::InvalidKey { server: "example.com".to_owned() });
    assert!(!refused.to_string().contains("sk-one"));
}

/// Why connecting to the server at `url`, sent the key, failed.
async fn unreachable_at(url: String) -> String {
    let server = McpServer::Remote { url, bearer: Some(Secret::new(KEY.to_owned())) };
    let refused = McpClient::connect(&server, Limits::default()).await.err().unwrap();
    let McpError::Unreachable { reason, .. } = &refused else {
        panic!("expected an unreachable server: {refused:?}");
    };
    assert!(!format!("{refused} {refused:?}").contains(KEY), "{refused:?}");
    reason.clone()
}

/// A closed port is refused on every OS, in the system's own words: "Connection refused" on
/// macOS and Linux, "actively refused it" on Windows.
#[tokio::test]
async fn connect_closed_port_names_the_refusal_without_the_key() {
    let closed = FakeProvider::closed_address().await.unwrap();

    let reason = unreachable_at(format!("{closed}/mcp?token={KEY}")).await;

    assert!(reason.contains("refused"), "{reason}");
}

/// The HTTP client says only "error decoding response body" for a reply cut off partway, and
/// the cause under it says the connection ended early.
#[tokio::test]
async fn connect_reply_cut_off_partway_names_why_it_stopped() {
    let body = br#"{"jsonrpc":"2.0","id":"#.to_vec();
    let page = Page::Interrupted { content_type: "application/json".to_owned(), body };
    let site = FakeSite::start(vec![("/mcp", page)]).await.unwrap();

    let reason = unreachable_at(site.url("/mcp")).await;

    assert!(reason.contains("end of file before message length reached"), "{reason}");
}

/// A reason keeps only the start of what a server sent, so a type longer than any media type
/// would push the end of the reason out.
#[tokio::test]
async fn connect_reply_of_a_very_long_type_names_its_start_and_ends_whole() {
    let long = format!("text/{}", "x".repeat(1_000));
    let headers = vec![("content-type".to_owned(), long.clone())];
    let page = Page::Complete { status: 200, headers, body: b"{}".to_vec() };
    let site = FakeSite::start(vec![("/mcp", page)]).await.unwrap();
    let server = McpServer::Remote { url: site.url("/mcp"), bearer: None };

    let refused = McpClient::connect(&server, Limits::default()).await.err().unwrap();

    let McpError::Malformed { reason, .. } = &refused else {
        panic!("expected a malformed reply: {refused:?}");
    };
    let start = long.get(..TYPE_SHOWN).unwrap();
    assert_eq!(*reason, format!("a reply of type '{start}'"));
}
