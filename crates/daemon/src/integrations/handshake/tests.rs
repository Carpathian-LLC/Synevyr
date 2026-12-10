use std::time::Duration;

use serde_json::json;
use synevyr_testkit::{FakeMcpHttp, HttpEra, ScriptedPeer};
use tokio::time::timeout;

use super::*;
use crate::integrations::fixtures::{LABEL, discovered, scripted_link, uncancelled_list};
use crate::integrations::{Limits, McpClient, McpServer};

const METHOD_NOT_FOUND: i64 = -32_601;
/// How long a script waits on the client before the test stops it, so a client that never
/// sends what the script expects fails the test instead of hanging it. Time is paused in the
/// tests that use it, so the wait costs nothing.
const PATIENCE: Duration = Duration::from_secs(60);

/// What a server from before 2026-07-28 answers to `initialize` at `version`.
fn initialized(version: &str) -> Value {
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "legacy-server", "version": "0.9.0" },
    })
}

/// The fake HTTP server, with no key.
fn remote(fake: &FakeMcpHttp) -> McpServer {
    McpServer::Remote { url: fake.url(), bearer: None }
}

/// The version each `initialize` the fake HTTP server received asked for, in order.
fn asked_versions(fake: &FakeMcpHttp) -> Vec<String> {
    let visits = fake.visits();
    let asked = visits.iter().filter(|visit| visit.rpc_method() == INITIALIZE);
    let versions = asked.filter_map(|visit| visit.body.pointer("/params/protocolVersion"));
    versions.filter_map(Value::as_str).map(str::to_owned).collect()
}

/// Refuses `server/discover` the way an older server does.
async fn refuse_discover(server: &mut ScriptedPeer) {
    let discover = server.receive(DISCOVER).await.unwrap();
    server.fail(&discover, METHOD_NOT_FOUND, "Method not found", Value::Null).await.unwrap();
}

/// Refuses `initialize` the way the MCP specification shows for a version the server doesn't
/// speak, listing `supported`.
async fn refuse_version(server: &mut ScriptedPeer, initialize: &Value, supported: &[&str]) {
    let requested = initialize.pointer("/params/protocolVersion");
    let offer = json!({ "supported": supported, "requested": requested });
    let code = i64::from(ErrorCode::INVALID_PARAMS.0);
    server.fail(initialize, code, "Unsupported protocol version", offer).await.unwrap();
}

#[tokio::test]
async fn run_modern_server_records_name_version_and_capabilities() {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive(DISCOVER).await.unwrap();
        server.reply(&discover, discovered()).await.unwrap();
        discover
    };

    let (agreed, discover) = tokio::join!(run(&link, LABEL), script);

    let (era, info) = agreed.unwrap();
    assert_eq!(era, Era::Modern(LATEST.to_owned()));
    assert_eq!(info.name, "scripted-server");
    assert_eq!(info.version, "4.2.0");
    assert_eq!(info.protocol_version, LATEST);
    assert_eq!(info.capabilities, json!({ "tools": { "listChanged": true } }));
    let meta = discover.pointer("/params/_meta").unwrap();
    assert_eq!(meta.get(META_VERSION), Some(&json!(LATEST)));
    assert_eq!(
        meta.pointer("/io.modelcontextprotocol~1clientInfo/name"),
        Some(&json!(CLIENT_NAME))
    );
}

#[tokio::test]
async fn run_server_without_discover_initializes_at_the_newest_older_version() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let initialize = server.receive(INITIALIZE).await.unwrap();
        server.reply(&initialize, initialized(LEGACY[0])).await.unwrap();
        let confirmed = server.receive(INITIALIZED).await.unwrap();
        (initialize, confirmed)
    };

    let (agreed, (initialize, _confirmed)) = tokio::join!(run(&link, LABEL), script);

    let (era, info) = agreed.unwrap();
    assert_eq!(era, Era::Legacy(LEGACY[0].to_owned()));
    assert_eq!(info.name, "legacy-server");
    assert_eq!(info.protocol_version, LEGACY[0]);
    assert_eq!(initialize.pointer("/params/protocolVersion"), Some(&json!(LEGACY[0])));
    assert_eq!(initialize.pointer("/params/clientInfo/name"), Some(&json!(CLIENT_NAME)));
}

#[tokio::test]
async fn run_server_answering_an_older_version_agrees_on_it() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let initialize = server.receive(INITIALIZE).await.unwrap();
        server.reply(&initialize, initialized("2024-11-05")).await.unwrap();
        server.receive(INITIALIZED).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    assert_eq!(agreed.unwrap().0, Era::Legacy("2024-11-05".to_owned()));
}

#[tokio::test]
async fn run_modern_server_offering_older_versions_negotiates_down() {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive(DISCOVER).await.unwrap();
        let offer = json!({ "supported": ["2025-03-26", "2024-11-05"], "requested": LATEST });
        let code = i64::from(UNSUPPORTED_VERSION);
        server.fail(&discover, code, "Unsupported protocol version", offer).await.unwrap();
        let initialize = server.receive(INITIALIZE).await.unwrap();
        server.reply(&initialize, initialized("2025-03-26")).await.unwrap();
        server.receive(INITIALIZED).await.unwrap();
        initialize
    };

    let (agreed, initialize) = tokio::join!(run(&link, LABEL), script);

    assert_eq!(agreed.unwrap().0, Era::Legacy("2025-03-26".to_owned()));
    assert_eq!(initialize.pointer("/params/protocolVersion"), Some(&json!("2025-03-26")));
}

#[tokio::test]
async fn run_server_offering_no_shared_version_is_unsupported() {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive(DISCOVER).await.unwrap();
        let offer = json!({ "supported": ["2027-03-01"] });
        let code = i64::from(UNSUPPORTED_VERSION);
        server.fail(&discover, code, "Unsupported protocol version", offer).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    let refused = agreed.unwrap_err();
    let offered = vec!["2027-03-01".to_owned()];
    assert_eq!(refused, McpError::UnsupportedVersion { server: LABEL.to_owned(), offered });
    assert!(refused.to_string().contains("speaks MCP 2027-03-01, and Synevyr speaks 2026-07-28"));
}

#[tokio::test]
async fn run_initialize_refused_with_a_version_list_is_unsupported() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let initialize = server.receive(INITIALIZE).await.unwrap();
        refuse_version(&mut server, &initialize, &["2024-10-07"]).await;
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    let offered = vec!["2024-10-07".to_owned()];
    assert_eq!(
        agreed.unwrap_err(),
        McpError::UnsupportedVersion { server: LABEL.to_owned(), offered }
    );
}

/// The MCP specification's own example: a server that doesn't speak the version asked for
/// refuses `initialize` and lists those it does, so the client asks again at one of them.
#[tokio::test(start_paused = true)]
async fn run_initialize_refused_with_a_shared_version_retries_at_the_newest_one_both_list() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let first = server.receive(INITIALIZE).await.unwrap();
        refuse_version(&mut server, &first, &["2024-10-07", "2025-03-26", "2025-06-18"]).await;
        let retried = server.receive(INITIALIZE).await.unwrap();
        server.reply(&retried, initialized("2025-06-18")).await.unwrap();
        server.receive(INITIALIZED).await.unwrap();
        retried
    };

    let (agreed, retried) = tokio::join!(run(&link, LABEL), timeout(PATIENCE, script));

    assert_eq!(agreed.unwrap().0, Era::Legacy("2025-06-18".to_owned()));
    assert_eq!(retried.unwrap().pointer("/params/protocolVersion"), Some(&json!("2025-06-18")));
}

#[tokio::test(start_paused = true)]
async fn run_initialize_refused_again_after_the_retry_is_unsupported_and_asks_no_more() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let first = server.receive(INITIALIZE).await.unwrap();
        refuse_version(&mut server, &first, &["2025-03-26"]).await;
        let retried = server.receive(INITIALIZE).await.unwrap();
        refuse_version(&mut server, &retried, &["2024-10-07"]).await;
        timeout(Duration::from_secs(1), server.next()).await
    };

    let (agreed, next) = tokio::join!(run(&link, LABEL), timeout(PATIENCE, script));

    let offered = vec!["2024-10-07".to_owned()];
    assert_eq!(
        agreed.unwrap_err(),
        McpError::UnsupportedVersion { server: LABEL.to_owned(), offered }
    );
    assert!(matches!(next, Ok(Err(_))), "the server was sent {next:?}");
}

/// Over HTTP the refusal comes as `400 Bad Request` with the error in its body, and the version
/// the retry agreed on is the one every later request names in its header.
#[tokio::test]
async fn connect_http_initialize_refused_with_a_shared_version_retries_and_speaks_it_after() {
    let fake = FakeMcpHttp::start(HttpEra::Strict).await.unwrap();

    let client = McpClient::connect(&remote(&fake), Limits::default()).await.unwrap();

    assert_eq!(client.server().protocol_version, "2025-06-18");
    assert_eq!(asked_versions(&fake), [LEGACY[0], "2025-06-18"]);
    let visits = fake.visits();
    let confirmed = visits.iter().find(|visit| visit.rpc_method() == INITIALIZED).unwrap();
    let named = confirmed.headers.get("mcp-protocol-version").map(String::as_str);
    assert_eq!(named, Some("2025-06-18"));
}

/// An older HTTP server may end its session at any time, and the client starts a new one with
/// the last `initialize` it sent, so that one must ask for the version the retry agreed on.
#[tokio::test]
async fn connect_http_after_a_version_retry_renews_an_ended_session_at_the_agreed_version() {
    let fake = FakeMcpHttp::start(HttpEra::Strict).await.unwrap();
    let client = McpClient::connect(&remote(&fake), Limits::default()).await.unwrap();
    fake.end_session();

    let listed = uncancelled_list(&client).await;

    assert!(listed.is_ok(), "{listed:?}");
    assert_eq!(asked_versions(&fake), [LEGACY[0], "2025-06-18", "2025-06-18"]);
}

#[tokio::test]
async fn run_initialize_answering_an_unknown_version_is_unsupported() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let initialize = server.receive(INITIALIZE).await.unwrap();
        server.reply(&initialize, initialized("2023-01-01")).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    let offered = vec!["2023-01-01".to_owned()];
    assert_eq!(
        agreed.unwrap_err(),
        McpError::UnsupportedVersion { server: LABEL.to_owned(), offered }
    );
}

/// A server that answers `initialize` at 2026-07-28 speaks a version Synevyr speaks too, so the
/// session goes on at it, with the handshake the server chose to answer.
#[tokio::test]
async fn run_initialize_answered_at_the_version_without_a_handshake_goes_on_at_it() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let initialize = server.receive(INITIALIZE).await.unwrap();
        server.reply(&initialize, initialized(LATEST)).await.unwrap();
        server.receive(INITIALIZED).await.unwrap()
    };

    let (agreed, _confirmed) = tokio::join!(run(&link, LABEL), script);

    let (era, info) = agreed.unwrap();
    assert_eq!(era, Era::Legacy(LATEST.to_owned()));
    assert_eq!(info.protocol_version, LATEST);
}

#[tokio::test]
async fn run_initialize_answered_at_a_version_synevyr_doesnt_speak_names_it_and_what_to_do() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        let initialize = server.receive(INITIALIZE).await.unwrap();
        server.reply(&initialize, initialized("2030-01-01")).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    let shown = agreed.unwrap_err().to_string();
    assert!(shown.contains("2030-01-01"), "{shown}");
    assert!(shown.contains("Update the server or Synevyr"), "{shown}");
}

/// Silence isn't an answer. A server still starting, such as one `npx` is downloading, answers
/// `server/discover` late, so only the handshake limit ends the wait.
#[tokio::test(start_paused = true)]
async fn run_silent_discover_waits_and_never_sends_initialize() {
    let (mut server, link) = scripted_link();
    let script = async {
        server.receive(DISCOVER).await.unwrap();
        timeout(Duration::from_secs(50), server.next()).await
    };

    let (waited, next) = tokio::join!(timeout(Duration::from_secs(50), run(&link, LABEL)), script);

    assert!(next.is_err(), "the server was sent {next:?}");
    assert!(waited.is_err(), "{waited:?}");
}

#[tokio::test(start_paused = true)]
async fn run_discover_answered_late_connects_in_the_modern_era() {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive(DISCOVER).await.unwrap();
        tokio::time::advance(Duration::from_secs(30)).await;
        server.reply(&discover, discovered()).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(timeout(Duration::from_secs(50), run(&link, LABEL)), script);

    assert_eq!(agreed.unwrap().unwrap().0, Era::Modern(LATEST.to_owned()));
}

/// MCP forbids cancelling `initialize`, so a handshake stopped while waiting on it sends the
/// server nothing more.
#[tokio::test(start_paused = true)]
async fn run_stopped_during_initialize_sends_no_cancel() {
    let (mut server, link) = scripted_link();
    let script = async {
        refuse_discover(&mut server).await;
        server.receive(INITIALIZE).await.unwrap();
    };

    let (stopped, ()) = tokio::join!(timeout(Duration::from_secs(30), run(&link, LABEL)), script);
    let next = timeout(Duration::from_secs(1), server.next()).await;

    assert!(stopped.is_err(), "{stopped:?}");
    assert!(next.is_err(), "the server was sent {next:?}");
}

#[tokio::test]
async fn run_discover_header_mismatch_is_refused() {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive(DISCOVER).await.unwrap();
        let code = i64::from(HEADER_MISMATCH);
        server.fail(&discover, code, "Header mismatch", Value::Null).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    assert!(
        matches!(agreed.unwrap_err(), McpError::Rpc { error, .. } if error.code.0 == HEADER_MISMATCH)
    );
}

#[tokio::test]
async fn run_discover_without_server_info_is_malformed() {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive(DISCOVER).await.unwrap();
        server.reply(&discover, json!({ "supportedVersions": [LATEST] })).await.unwrap();
    };

    let (agreed, ()) = tokio::join!(run(&link, LABEL), script);

    assert!(matches!(agreed.unwrap_err(), McpError::Malformed { .. }));
}

#[test]
fn era_stamp_modern_adds_meta_and_keeps_the_params() {
    let stamped = Era::Modern(LATEST.to_owned()).stamp(json!({ "cursor": "c2" }));

    assert_eq!(stamped.get("cursor"), Some(&json!("c2")));
    assert_eq!(
        stamped.pointer("/_meta").and_then(|meta| meta.get(META_VERSION)),
        Some(&json!(LATEST))
    );
    assert!(stamped.pointer("/_meta").and_then(|meta| meta.get(META_CAPABILITIES)).is_some());
}

#[test]
fn era_stamp_legacy_leaves_the_params_alone() {
    let params = json!({ "cursor": "c2" });

    assert_eq!(Era::Legacy(LEGACY[0].to_owned()).stamp(params.clone()), params);
}

#[test]
fn era_complete_input_required_names_what_was_asked() {
    let result = json!({
        "resultType": "input_required",
        "inputRequests": { "q1": { "method": "elicitation/create", "params": {} } },
    });

    let stopped = Era::Modern(LATEST.to_owned()).complete(result, LABEL, "tools/call").unwrap_err();

    let asks = vec!["elicitation/create".to_owned()];
    let expected =
        McpError::InputRequired { server: LABEL.to_owned(), method: "tools/call".to_owned(), asks };
    assert_eq!(stopped, expected);
}

#[test]
fn era_complete_legacy_result_type_is_not_read() {
    let result = json!({ "resultType": "input_required", "content": [] });

    assert_eq!(
        Era::Legacy(LEGACY[0].to_owned()).complete(result.clone(), LABEL, "tools/call"),
        Ok(result)
    );
}

#[test]
fn era_complete_unknown_result_type_is_malformed() {
    let result = json!({ "resultType": "partial" });

    let refused = Era::Modern(LATEST.to_owned()).complete(result, LABEL, "tools/call").unwrap_err();

    assert!(matches!(refused, McpError::Malformed { .. }));
}
