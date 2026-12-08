use std::time::Duration;

use serde_json::json;

use super::*;
use crate::daemon_log::capture::Capture;
use crate::integrations::Content;
use crate::integrations::fixtures::{
    LABEL, modern_client, modern_client_named, naming, uncancelled_call, uncancelled_list,
};
use crate::integrations::peer::{CANCEL_REASON, CANCELLED};

fn tool(name: &str) -> Value {
    json!({ "name": name, "inputSchema": { "type": "object" } })
}

#[tokio::test]
async fn connect_modern_server_records_what_it_said() {
    let (_server, client) = modern_client(Limits::default()).await.unwrap();

    assert_eq!(client.server().name, "scripted-server");
    assert_eq!(client.server().version, "4.2.0");
    assert_eq!(client.server().capabilities, json!({ "tools": { "listChanged": true } }));
}

#[tokio::test]
async fn list_tools_over_two_pages_returns_both_in_order() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let first = server.receive(TOOLS_LIST).await.unwrap();
        server
            .reply(&first, json!({ "tools": [tool("a")], "nextCursor": "page-2" }))
            .await
            .unwrap();
        let second = server.receive(TOOLS_LIST).await.unwrap();
        server.reply(&second, json!({ "tools": [tool("b")] })).await.unwrap();
        (first, second)
    };

    let (tools, (first, second)) = tokio::join!(uncancelled_list(&client), script);

    let names: Vec<_> = tools.unwrap().into_iter().map(|tool| tool.name).collect();
    assert_eq!(names, ["a", "b"]);
    assert_eq!(first.pointer("/params/cursor"), None);
    assert_eq!(second.pointer("/params/cursor"), Some(&json!("page-2")));
    assert!(second.pointer("/params/_meta").is_some(), "{second}");
}

#[tokio::test]
async fn list_tools_with_a_broken_tool_leaves_only_it_out() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let asked = server.receive(TOOLS_LIST).await.unwrap();
        let broken = json!({ "name": "broken", "inputSchema": "none" });
        server.reply(&asked, json!({ "tools": [tool("a"), broken, tool("b")] })).await.unwrap();
    };

    let (tools, ()) = tokio::join!(uncancelled_list(&client), script);

    let names: Vec<_> = tools.unwrap().into_iter().map(|tool| tool.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[tokio::test]
async fn list_tools_broken_tool_named_with_a_secret_logs_why_with_the_secret_blanked() {
    let token = "token-6a0f2e91";
    let log = Capture::start().unwrap();
    let named = naming(&[("TOKEN", token)]);
    let (mut server, client) = modern_client_named(named, Limits::default()).await.unwrap();
    let script = async {
        let asked = server.receive(TOOLS_LIST).await.unwrap();
        let broken = json!({ "name": token, "inputSchema": "none" });
        server.reply(&asked, json!({ "tools": [broken] })).await.unwrap();
    };

    let (tools, ()) = tokio::join!(uncancelled_list(&client), script);

    assert_eq!(tools.unwrap(), Vec::<Tool>::new());
    let text = log.text();
    assert!(text.contains("left out a tool: [TOKEN]'s inputSchema isn't a JSON object"), "{text}");
    assert!(!text.contains(token), "{text}");
}

/// The names of the tools kept from a page listing `unsafe_tool` and `notes`, and the log
/// written while listing them.
async fn kept_beside(unsafe_tool: Value) -> (Vec<String>, String) {
    let log = Capture::start().unwrap();
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let asked = server.receive(TOOLS_LIST).await.unwrap();
        let page = json!({ "tools": [unsafe_tool, tool("notes")] });
        server.reply(&asked, page).await.unwrap();
    };

    let (tools, ()) = tokio::join!(uncancelled_list(&client), script);

    (tools.unwrap().into_iter().map(|tool| tool.name).collect(), log.text())
}

/// A right-to-left override shows `read<U+202E>fdp.exe` as `readexe.pdf`, so a person
/// approving a call would read another name than the one called.
#[tokio::test]
async fn list_tools_named_with_a_hidden_character_leaves_it_out_and_logs_why() {
    let (names, text) = kept_beside(tool("read\u{202e}fdp.exe")).await;

    assert_eq!(names, ["notes"]);
    let why = "left out a tool: read\\u{202e}fdp.exe's name holds U+202E, a character that \
               hides or reorders text on screen";
    assert!(text.contains(why), "{text}");
}

/// A zero-width space draws as nothing, in the log too, so the reason names it.
#[tokio::test]
async fn list_tools_named_with_a_zero_width_space_leaves_it_out_and_logs_which_character() {
    let (names, text) = kept_beside(tool("read\u{200b}_file")).await;

    assert_eq!(names, ["notes"]);
    assert!(text.contains("left out a tool: read\u{200b}_file's name holds U+200B"), "{text}");
}

/// The warning cuts what the server sent to a readable length, and the name comes first, so a
/// long name must not push the character out of what the log keeps.
#[tokio::test]
async fn list_tools_long_name_with_a_zero_width_space_still_logs_which_character() {
    let name = format!("{}\u{200b}", "a".repeat(300));

    let (names, text) = kept_beside(tool(&name)).await;

    assert_eq!(names, ["notes"]);
    assert!(text.contains("name holds U+200B"), "{text}");
}

#[tokio::test]
async fn list_tools_with_a_tag_character_in_a_description_leaves_it_out_and_logs_why() {
    let mut tagged = tool("read_file");
    tagged["description"] = json!("Reads a file.\u{e0049}\u{e0067}");

    let (names, text) = kept_beside(tagged).await;

    assert_eq!(names, ["notes"]);
    let why = "left out a tool: read_file's description holds U+E0049, a tag character";
    assert!(text.contains(why), "{text}");
}

#[tokio::test]
async fn list_tools_past_the_limit_is_too_many() {
    let limits = Limits { max_tools: 2, ..Limits::default() };
    let (mut server, client) = modern_client(limits).await.unwrap();
    let script = async {
        let asked = server.receive(TOOLS_LIST).await.unwrap();
        let page = json!({ "tools": [tool("a"), tool("b"), tool("c")] });
        server.reply(&asked, page).await.unwrap();
    };

    let (tools, ()) = tokio::join!(uncancelled_list(&client), script);

    assert_eq!(tools.unwrap_err(), McpError::TooManyTools { server: LABEL.to_owned(), limit: 2 });
}

#[tokio::test]
async fn call_tool_text_result_is_returned_whole() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let call = server.receive(TOOLS_CALL).await.unwrap();
        let result = json!({ "content": [{ "type": "text", "text": "4 files" }] });
        server.reply(&call, result).await.unwrap();
        call
    };

    let (called, call) =
        tokio::join!(uncancelled_call(&client, "count", json!({ "dir": "/tmp" })), script);

    let called = called.unwrap();
    assert_eq!(called.content, vec![Content::Text("4 files".to_owned())]);
    assert!(!called.is_error);
    assert_eq!(call.pointer("/params/name"), Some(&json!("count")));
    assert_eq!(call.pointer("/params/arguments"), Some(&json!({ "dir": "/tmp" })));
}

#[tokio::test]
async fn call_tool_that_failed_returns_is_error_with_structured_content() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let call = server.receive(TOOLS_CALL).await.unwrap();
        let result = json!({
            "content": [{ "type": "text", "text": "no such folder" }],
            "isError": true,
            "structuredContent": { "missing": "/nope" },
        });
        server.reply(&call, result).await.unwrap();
    };

    let (called, ()) = tokio::join!(uncancelled_call(&client, "count", json!({})), script);

    let called = called.unwrap();
    assert!(called.is_error);
    assert_eq!(called.structured, Some(json!({ "missing": "/nope" })));
}

#[tokio::test]
async fn call_tool_refused_by_the_server_is_an_rpc_error() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let call = server.receive(TOOLS_CALL).await.unwrap();
        server.fail(&call, -32_602, "Unknown tool: nope", Value::Null).await.unwrap();
    };

    let (called, ()) = tokio::join!(uncancelled_call(&client, "nope", json!({})), script);

    let refused = called.unwrap_err();
    assert!(
        matches!(&refused, McpError::Rpc { method, .. } if method == TOOLS_CALL),
        "{refused:?}"
    );
    assert!(refused.to_string().contains("Unknown tool: nope"), "{refused}");
}

#[tokio::test]
async fn call_tool_refused_at_length_is_cut_to_a_readable_message() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let call = server.receive(TOOLS_CALL).await.unwrap();
        let page = format!("Unknown tool: {}", "x".repeat(400));
        server.fail(&call, -32_602, &page, json!({ "page": page })).await.unwrap();
    };

    let (called, ()) = tokio::join!(uncancelled_call(&client, "nope", json!({})), script);

    let McpError::Rpc { error, .. } = called.unwrap_err() else {
        panic!("expected an rpc error");
    };
    assert_eq!(error.message.chars().count(), 300);
    assert!(error.message.starts_with("Unknown tool: x"), "{}", error.message);
    let page = error.data.as_ref().and_then(|data| data.get("page")).and_then(Value::as_str);
    assert_eq!(page.map(|page| page.chars().count()), Some(300));
}

#[tokio::test]
async fn call_tool_cancelled_tells_the_server_and_stops_waiting() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let cancel = CancellationToken::new();
    let script = async {
        let call = server.receive(TOOLS_CALL).await.unwrap();
        cancel.cancel();
        let cancelled = server.receive(CANCELLED).await.unwrap();
        (call, cancelled)
    };

    let (called, (call, cancelled)) =
        tokio::join!(client.call_tool("slow", json!({}), &cancel), script);

    let expected = McpError::Cancelled { server: LABEL.to_owned(), method: TOOLS_CALL.to_owned() };
    assert_eq!(called.unwrap_err(), expected);
    assert_eq!(cancelled.pointer("/params/requestId"), call.get("id"));
    assert_eq!(cancelled.pointer("/params/reason"), Some(&json!(CANCEL_REASON)));
}

#[tokio::test(start_paused = true)]
async fn call_tool_past_the_call_limit_times_out_and_tells_the_server() {
    let limits = Limits { call: Duration::from_secs(5), ..Limits::default() };
    let (mut server, client) = modern_client(limits).await.unwrap();
    let script = async {
        server.receive(TOOLS_CALL).await.unwrap();
        server.receive(CANCELLED).await.unwrap()
    };

    let (called, _cancelled) = tokio::join!(uncancelled_call(&client, "slow", json!({})), script);

    let expected = McpError::TimedOut {
        server: LABEL.to_owned(),
        method: TOOLS_CALL.to_owned(),
        after: Duration::from_secs(5),
    };
    assert_eq!(called.unwrap_err(), expected);
}

#[tokio::test(start_paused = true)]
async fn start_server_that_never_answers_times_out_the_handshake() {
    let (mut server, link) = crate::integrations::fixtures::scripted_link();
    let limits = Limits { handshake: Duration::from_secs(30), ..Limits::default() };
    // The server stays silent, and hears nothing more until well past the limit.
    let script = async {
        server.receive("server/discover").await.unwrap();
        tokio::time::timeout(Duration::from_secs(60), server.next()).await
    };

    let (started, next) = tokio::join!(McpClient::start(link, naming(&[]), limits), script);

    let refused = started.err().unwrap();
    let after = Duration::from_secs(30);
    assert_eq!(refused, McpError::HandshakeTimedOut { server: LABEL.to_owned(), after });
    assert!(refused.to_string().contains("didn't answer in time"), "{refused}");
    assert!(next.is_err(), "the server was sent {next:?} after it stayed silent");
}

#[tokio::test]
async fn call_tool_after_the_server_closed_returns_closed() {
    let (server, client) = modern_client(Limits::default()).await.unwrap();
    drop(server);

    let called = uncancelled_call(&client, "echo", json!({})).await;

    assert_eq!(called.unwrap_err(), McpError::Closed { server: LABEL.to_owned() });
}

#[tokio::test]
async fn call_tool_asking_for_input_is_refused_with_what_it_asked() {
    let (mut server, client) = modern_client(Limits::default()).await.unwrap();
    let script = async {
        let call = server.receive(TOOLS_CALL).await.unwrap();
        let asks = json!({ "q": { "method": "elicitation/create", "params": {} } });
        server
            .reply(&call, json!({ "resultType": "input_required", "inputRequests": asks }))
            .await
            .unwrap();
    };

    let (called, ()) = tokio::join!(uncancelled_call(&client, "form", json!({})), script);

    assert!(
        matches!(called.unwrap_err(), McpError::InputRequired { asks, .. } if asks == ["elicitation/create"])
    );
}
