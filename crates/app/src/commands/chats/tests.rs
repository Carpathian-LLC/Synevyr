use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::Wire;
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, WORKSPACE};
use tauri::WebviewWindow;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use crate::commands::tests::{console, failure, invoke, make_workspace};

/// The conversation id Chat makes for a new chat.
const CHAT: &str = "5d2c7a10-8e3b-4f6a-b1c9-0a7d3e2f4b18";

/// A console with a model that answers `Sure.` and the workspace [`WORKSPACE`] made.
fn chatting(daemon: &TestDaemon) -> (WebviewWindow<MockRuntime>, FakeProvider) {
    let reply = Reply::Text(vec!["Sure.".into()]);
    let fake = block_on(FakeProvider::start(Wire::OpenAi, &["m"], reply)).unwrap();
    let window = console(daemon);
    let provider = json!({ "catalog": "ollama", "baseUrl": fake.base_url() });
    invoke(&window, "add_provider", provider).unwrap();
    make_workspace(&window);
    (window, fake)
}

/// Asks `Plan the scan` in chat [`CHAT`] the way Chat does.
fn ask(window: &WebviewWindow<MockRuntime>) -> Result<Value, Value> {
    let messages = json!([{ "role": "user", "content": "Plan the scan" }]);
    let question = json!({ "model": null, "messages": messages, "conversation": CHAT,
        "workspace": WORKSPACE });
    let args = json!({ "request": "r1", "question": question,
        "onDelta": "__CHANNEL__:1", "onCall": "__CHANNEL__:2" });
    invoke(window, "ask", args)
}

#[test]
fn chats_lists_an_answered_chat_and_chat_opens_it_with_the_reply() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _fake) = chatting(&daemon);
    ask(&window).unwrap();
    let listed = invoke(&window, "chats", json!({ "workspace": WORKSPACE })).unwrap();
    assert_eq!(
        (listed[0]["id"].as_str(), listed[0]["title"].as_str()),
        (Some(CHAT), Some("Plan the scan"))
    );
    let saved = invoke(&window, "chat", json!({ "id": CHAT })).unwrap();
    assert_eq!(saved["messages"][1], json!({ "role": "assistant", "content": "Sure." }));
}

#[test]
fn delete_chat_removes_it_and_then_says_it_is_gone() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _fake) = chatting(&daemon);
    ask(&window).unwrap();
    invoke(&window, "delete_chat", json!({ "id": CHAT })).unwrap();
    assert_eq!(invoke(&window, "chats", json!({ "workspace": WORKSPACE })).unwrap(), json!([]));
    let gone = failure(invoke(&window, "delete_chat", json!({ "id": CHAT })));
    assert_eq!(gone.0, ErrorCode::CHAT_NOT_FOUND.0);
}
