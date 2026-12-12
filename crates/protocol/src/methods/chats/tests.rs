use serde_json::json;

use super::{CHAT_DELETE, CHAT_GET, CHAT_LIST, ChatSummary, SavedChat};
use crate::ErrorCode;
use crate::methods::{CATALOG, ChatMessage, Role};

/// The errors the catalog lists for `method`.
fn errors(method: &str) -> &'static [ErrorCode] {
    CATALOG.iter().find(|spec| spec.name == method).map(|spec| spec.errors).unwrap_or_default()
}

#[test]
fn chat_methods_are_in_the_catalog_with_each_error_they_answer_with() {
    assert!(errors(CHAT_LIST).contains(&ErrorCode::WORKSPACE_NOT_FOUND));
    assert!(errors(CHAT_GET).contains(&ErrorCode::CHAT_NOT_FOUND));
    assert!(errors(CHAT_DELETE).contains(&ErrorCode::CHAT_NOT_FOUND));
}

#[test]
fn saved_chat_puts_its_summary_beside_its_messages_and_leaves_off_a_missing_playbook() {
    let summary = ChatSummary {
        id: "c1".into(),
        title: "Hi".into(),
        model: "fake/one".into(),
        playbook: None,
        updated_at: 7,
    };
    let message = ChatMessage { role: Role::User, content: "Hi".into(), echo: None };
    let wire = serde_json::to_value(SavedChat { summary, messages: vec![message] }).unwrap();
    assert_eq!(
        wire,
        json!({"id": "c1", "title": "Hi", "model": "fake/one", "updated_at": 7,
               "messages": [{"role": "user", "content": "Hi"}]})
    );
}
