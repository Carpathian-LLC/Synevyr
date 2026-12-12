//! Conformance: `session.complete` saves a chat that names its conversation, and
//! `chat.list`, `chat.get` and `chat.delete` read and remove it.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{ChatMessage, ChatSummary, CompleteParams, Role, Wire};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, WORKSPACE, code, connected_daemon_through};

/// The conversation id the console would make for a new chat.
const CHAT: &str = "0b6f1c2e-4f7a-4c1d-9a8e-2d3c4b5a6f70";

fn ask(conversation: Option<&str>, said: &[&str]) -> CompleteParams {
    let messages = said
        .iter()
        .enumerate()
        .map(|(at, text)| ChatMessage {
            role: if at % 2 == 0 { Role::User } else { Role::Assistant },
            content: (*text).to_owned(),
            echo: None,
        })
        .collect();
    CompleteParams {
        model: None,
        messages,
        playbook: None,
        conversation: conversation.map(str::to_owned),
        workspace: Some(WORKSPACE),
    }
}

async fn chatting() -> (TestDaemon, synevyr_client::Client, FakeProvider) {
    let reply = Reply::Text(vec!["Sure.".into()]);
    let fake = FakeProvider::start(Wire::OpenAi, &["m1"], reply).await.unwrap();
    connected_daemon_through(fake, "openai", Some("p"), Some("k")).await
}

#[tokio::test]
async fn session_complete_with_a_conversation_saves_every_message_and_the_reply() {
    let (_daemon, mut client, _fake) = chatting().await;
    let first = ask(Some(CHAT), &["Plan the scan\nfor Acme"]);
    client.complete(&first, |_| {}, pending()).await.unwrap();
    let next = ask(Some(CHAT), &["Plan the scan\nfor Acme", "Sure.", "Go on"]);
    client.complete(&next, |_| {}, pending()).await.unwrap();
    let listed = client.chats(WORKSPACE).await.unwrap().chats;
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].title.as_str(), listed[0].model.as_str()), ("Plan the scan", "p/m1"));
    let saved = client.chat(CHAT).await.unwrap();
    let said: Vec<&str> = saved.messages.iter().map(|m| m.content.as_str()).collect();
    assert_eq!(said, ["Plan the scan\nfor Acme", "Sure.", "Go on", "Sure."]);
}

#[tokio::test]
async fn session_complete_without_a_conversation_saves_nothing() {
    let (_daemon, mut client, _fake) = chatting().await;
    client.complete(&ask(None, &["hello"]), |_| {}, pending()).await.unwrap();
    assert_eq!(client.chats(WORKSPACE).await.unwrap().chats, Vec::<ChatSummary>::new());
}

#[tokio::test]
async fn chat_delete_removes_it_and_a_second_delete_is_chat_not_found() {
    let (_daemon, mut client, _fake) = chatting().await;
    client.complete(&ask(Some(CHAT), &["hello"]), |_| {}, pending()).await.unwrap();
    client.delete_chat(CHAT).await.unwrap();
    assert_eq!(client.chats(WORKSPACE).await.unwrap().chats, Vec::<ChatSummary>::new());
    assert_eq!(code(client.delete_chat(CHAT).await), ErrorCode::CHAT_NOT_FOUND);
    assert_eq!(code(client.chat(CHAT).await), ErrorCode::CHAT_NOT_FOUND);
}

#[tokio::test]
async fn chat_list_for_a_missing_workspace_is_workspace_not_found() {
    let (_daemon, mut client, _fake) = chatting().await;
    assert_eq!(code(client.chats(99).await), ErrorCode::WORKSPACE_NOT_FOUND);
}
