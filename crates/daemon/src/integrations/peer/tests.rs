use std::time::Duration;

use serde_json::json;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::message::Outcome;
use synevyr_testkit::ScriptedPeer;
use tokio_util::sync::CancellationToken;

use super::*;
use crate::integrations::MAX_MESSAGE;
use crate::integrations::fixtures::{LABEL, naming};

/// A peer talking to a scripted server, the transport's half of it, and the token that stops
/// it.
fn started(max: usize) -> (ScriptedPeer, Peer, Ending, CancellationToken) {
    let (server, client) = ScriptedPeer::connect();
    let (read, write) = tokio::io::split(client);
    let stop = CancellationToken::new();
    let (peer, ending) = start(read, write, naming(&[]), max, stop.clone());
    (server, peer, ending, stop)
}

fn request(line: &str) -> Request {
    let parsed = Message::parse(line).unwrap();
    let Message::Request(request) = parsed else {
        panic!("not a request: {parsed:?}");
    };
    request
}

#[tokio::test]
async fn request_answered_out_of_order_gets_its_own_answer() {
    let (mut server, peer, _ending, _stop) = started(MAX_MESSAGE);
    let script = async {
        let first = server.receive("first").await.unwrap();
        let second = server.receive("second").await.unwrap();
        server.reply(&second, json!("two")).await.unwrap();
        server.reply(&first, json!("one")).await.unwrap();
    };

    let (first, second, ()) = tokio::join!(
        peer.request("first", json!({}), false),
        peer.request("second", json!({}), false),
        script,
    );

    assert_eq!(first.unwrap(), Outcome::Result(json!("one")));
    assert_eq!(second.unwrap(), Outcome::Result(json!("two")));
}

#[tokio::test]
async fn request_after_output_that_isnt_json_still_gets_its_answer() {
    let (mut server, peer, _ending, _stop) = started(MAX_MESSAGE);
    let script = async {
        let asked = server.receive("tools/list").await.unwrap();
        server.send_raw("\nrunning 1 test\n{ not json\n").await.unwrap();
        server.send(&json!({ "jsonrpc": "2.0", "method": "notifications/message" })).await.unwrap();
        server.reply(&asked, json!({ "tools": [] })).await.unwrap();
    };

    let (answered, ()) = tokio::join!(peer.request("tools/list", json!({}), false), script);

    assert_eq!(answered.unwrap(), Outcome::Result(json!({ "tools": [] })));
}

#[tokio::test]
async fn dispatch_server_ping_is_answered_with_an_empty_result() {
    let (mut server, _peer, _ending, _stop) = started(MAX_MESSAGE);

    server.send(&json!({ "jsonrpc": "2.0", "id": "p1", "method": "ping" })).await.unwrap();

    let answer = server.next().await.unwrap().unwrap();
    assert_eq!(answer, json!({ "jsonrpc": "2.0", "id": "p1", "result": {} }));
}

#[tokio::test]
async fn dispatch_server_sampling_request_is_answered_method_not_found() {
    let (mut server, _peer, _ending, _stop) = started(MAX_MESSAGE);
    let asked =
        json!({ "jsonrpc": "2.0", "id": 9, "method": "sampling/createMessage", "params": {} });

    server.send(&asked).await.unwrap();

    let answer = server.next().await.unwrap().unwrap();
    assert_eq!(answer.get("id"), Some(&json!(9)));
    assert_eq!(answer.pointer("/error/code"), Some(&json!(ErrorCode::METHOD_NOT_FOUND.0)));
}

/// A batch is how MCP 2025-03-26 lets a server send several messages as one line.
#[tokio::test(start_paused = true)]
async fn dispatch_batch_delivers_the_answer_and_answers_each_request() {
    let (mut server, peer, _ending, _stop) = started(MAX_MESSAGE);
    let script = async {
        let asked = server.receive("tools/list").await.unwrap();
        let batch = json!([
            { "jsonrpc": "2.0", "id": "p1", "method": "ping" },
            { "jsonrpc": "2.0", "id": asked.get("id"), "result": { "tools": [] } },
        ]);
        server.send(&batch).await.unwrap();
        server.next().await.unwrap().unwrap()
    };

    let asking =
        tokio::time::timeout(Duration::from_secs(5), peer.request("tools/list", json!({}), false));
    let (answered, pong) = tokio::join!(asking, script);

    assert_eq!(answered.unwrap().unwrap(), Outcome::Result(json!({ "tools": [] })));
    assert_eq!(pong, json!({ "jsonrpc": "2.0", "id": "p1", "result": {} }));
}

#[test]
fn answer_roots_and_elicitation_are_method_not_found() {
    for method in ["roots/list", "elicitation/create"] {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": method }).to_string();

        let answer = answer(&request(&line), &naming(&[]).scrubber);

        assert_eq!(answer.pointer("/error/code"), Some(&json!(ErrorCode::METHOD_NOT_FOUND.0)));
        let message = answer.pointer("/error/message").and_then(Value::as_str).unwrap();
        assert!(message.contains(method), "{message}");
    }
}

#[tokio::test]
async fn request_dropped_while_waiting_sends_cancelled() {
    let (mut server, peer, _ending, _stop) = started(MAX_MESSAGE);
    let mut call = Box::pin(peer.request("tools/call", json!({}), false));
    let asked = tokio::select! {
        answered = &mut call => panic!("answered without a reply: {answered:?}"),
        asked = server.receive("tools/call") => asked.unwrap(),
    };

    drop(call);

    let cancelled = server.receive(CANCELLED).await.unwrap();
    assert_eq!(cancelled.pointer("/params/requestId"), asked.get("id"));
    assert_eq!(cancelled.pointer("/params/reason"), Some(&json!(CANCEL_REASON)));
}

#[tokio::test]
async fn request_probe_dropped_while_waiting_sends_no_cancel() {
    let (mut server, peer, _ending, _stop) = started(MAX_MESSAGE);
    let mut probe = Box::pin(peer.request("server/discover", json!({}), true));
    tokio::select! {
        answered = &mut probe => panic!("answered without a reply: {answered:?}"),
        asked = server.receive("server/discover") => drop(asked.unwrap()),
    };

    drop(probe);
    peer.notify("notifications/initialized", &json!({}));

    server.receive("notifications/initialized").await.unwrap();
}

#[tokio::test]
async fn request_answered_after_it_returned_sends_no_cancel() {
    let (mut server, peer, _ending, _stop) = started(MAX_MESSAGE);
    let script = async {
        let asked = server.receive("tools/list").await.unwrap();
        server.reply(&asked, json!({})).await.unwrap();
    };
    let (answered, ()) = tokio::join!(peer.request("tools/list", json!({}), false), script);
    answered.unwrap();

    peer.notify("notifications/initialized", &json!({}));

    server.receive("notifications/initialized").await.unwrap();
}

#[tokio::test]
async fn read_line_longer_than_the_limit_ends_with_malformed() {
    let (mut server, peer, Ending { reader, ended }, _stop) = started(64);
    let script = async {
        server.receive("tools/list").await.unwrap();
        server.send_raw(&format!("{}\n", "x".repeat(65))).await.unwrap();
        let broken = reader.await.unwrap();
        ended.send_replace(broken.clone());
        broken
    };

    let (answered, broken) = tokio::join!(peer.request("tools/list", json!({}), false), script);

    let broken = broken.unwrap();
    assert!(matches!(&broken, McpError::Malformed { reason, .. } if reason.contains("64")));
    assert_eq!(answered.unwrap_err(), broken);
}

#[tokio::test]
async fn request_after_the_output_ended_returns_why() {
    let (server, peer, Ending { reader, ended }, _stop) = started(MAX_MESSAGE);
    drop(server);
    assert_eq!(reader.await.unwrap(), None);
    ended.send_replace(Some(McpError::Closed { server: LABEL.to_owned() }));

    let answered = peer.request("tools/list", json!({}), false).await;

    assert_eq!(answered.unwrap_err(), McpError::Closed { server: LABEL.to_owned() });
}

/// A process the server started can hold its output open past the kill, so the transport
/// stops the reader before the output ends.
#[tokio::test(start_paused = true)]
async fn request_waiting_when_the_reader_is_stopped_returns_why() {
    let (mut server, peer, Ending { reader, ended }, _stop) = started(MAX_MESSAGE);
    let script = async {
        server.receive("tools/list").await.unwrap();
        reader.abort();
        assert!(reader.await.unwrap_err().is_cancelled());
        ended.send_replace(Some(McpError::Closed { server: LABEL.to_owned() }));
    };

    let asking =
        tokio::time::timeout(Duration::from_secs(5), peer.request("tools/list", json!({}), false));
    let (answered, ()) = tokio::join!(asking, script);

    let answered = answered.expect("the request outlived the conversation");
    assert_eq!(answered.unwrap_err(), McpError::Closed { server: LABEL.to_owned() });
}

#[tokio::test(start_paused = true)]
async fn write_after_stop_sends_nothing() {
    let (mut server, peer, _ending, stop) = started(MAX_MESSAGE);
    peer.notify("first", &json!({}));
    server.receive("first").await.unwrap();

    stop.cancel();
    peer.notify("second", &json!({}));

    let after = tokio::time::timeout(Duration::from_secs(1), server.next()).await;
    assert!(after.is_err(), "the server got {after:?}");
}
