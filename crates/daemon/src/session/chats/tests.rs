use serde_json::json;
use synevyr_protocol::methods::{CallStatus, Grade, ToolCallInfo};

use super::Chats;

/// Call `id` of `web.fetch` with `status`.
fn web_fetch(id: &str, status: CallStatus) -> ToolCallInfo {
    ToolCallInfo {
        id: id.into(),
        tool: "web.fetch".into(),
        grade: Grade::G2,
        arguments: json!({}),
        status,
        result: None,
        grant: None,
    }
}

#[test]
fn waiting_finds_the_chat_of_a_waiting_call_until_it_stops_waiting() {
    let chats = Chats::default();
    chats.open("a", None);
    chats.open("b", None);
    chats.changed("b", &web_fetch("c-b-0-0", CallStatus::Waiting));
    let (chat, call) = chats.waiting("c-b-0-0").unwrap();
    assert_eq!((chat.as_str(), call.tool.as_str()), ("b", "web.fetch"));
    assert!(chats.waiting("c-a-0-0").is_none());
    // A later call announced meanwhile leaves the waiting one in place.
    chats.changed("b", &web_fetch("c-b-0-1", CallStatus::Pending));
    assert!(chats.waiting("c-b-0-0").is_some());
    chats.changed("b", &web_fetch("c-b-0-0", CallStatus::Running));
    assert!(chats.waiting("c-b-0-0").is_none());
}

#[test]
fn a_closed_chat_takes_no_approval_and_forgets_the_ones_it_had() {
    let chats = Chats::default();
    chats.open("a", None);
    chats.changed("a", &web_fetch("c-a-0-0", CallStatus::Waiting));
    assert!(chats.grant("a", "web.fetch", "c-a-0-0"));
    chats.close("a");
    assert!(chats.waiting("c-a-0-0").is_none());
    assert_eq!(chats.standing("a", "web.fetch"), None);
    assert!(!chats.grant("a", "web.fetch", "c-a-0-1"));
    chats.changed("a", &web_fetch("c-a-0-1", CallStatus::Waiting));
    assert!(chats.waiting("c-a-0-1").is_none(), "a closed chat keeps nothing");
}

#[test]
fn an_approval_covers_only_the_chat_it_was_given_to() {
    let chats = Chats::default();
    chats.open("a", None);
    chats.open("b", None);
    assert!(chats.grant("a", "web.fetch", "c-a-0-0"));
    assert_eq!(chats.standing("b", "web.fetch"), None);
    assert_eq!(chats.standing("a", "web.fetch").as_deref(), Some("c-a-0-0"));
    chats.revoke("a", "c-a-0-0");
    assert_eq!(chats.standing("a", "web.fetch"), None);
}

#[test]
fn an_approval_in_a_conversation_outlasts_its_answer_into_the_next_one() {
    let chats = Chats::default();
    chats.open("a", Some("k"));
    assert!(chats.grant("a", "web.fetch", "c-a-0-0"));
    chats.close("a");
    chats.open("b", Some("k"));
    chats.open("c", Some("other"));
    chats.open("d", None);
    assert_eq!(chats.standing("b", "web.fetch").as_deref(), Some("c-a-0-0"));
    assert_eq!(chats.standing("c", "web.fetch"), None);
    assert_eq!(chats.standing("d", "web.fetch"), None);
    chats.revoke("b", "c-a-0-0");
    assert_eq!(chats.standing("b", "web.fetch"), None);
}

#[test]
fn the_conversation_used_longest_ago_lapses_past_the_limit() {
    let chats = Chats::default();
    for at in 0..=super::MAX_CONVERSATIONS {
        let chat = format!("a{at}");
        chats.open(&chat, Some(&format!("k{at}")));
        assert!(chats.grant(&chat, "web.fetch", &format!("c-{chat}-0-0")));
    }
    let newest = format!("k{}", super::MAX_CONVERSATIONS);
    chats.open("old", Some("k0"));
    chats.open("new", Some(&newest));
    assert_eq!(chats.standing("old", "web.fetch"), None);
    assert!(chats.standing("new", "web.fetch").is_some());
}
