use serde_json::json;
use synevyr_protocol::ErrorCode;
use synevyr_testkit::TestDaemon;
use tauri::async_runtime::block_on;

use super::super::tests::{console, failure, invoke};

#[test]
fn keep_or_discard_suggestion_of_an_unknown_id_fails_on_the_id_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let missing = (ErrorCode::SUGGESTION_NOT_FOUND.0, Some("/id".to_owned()));
    assert_eq!(failure(invoke(&window, "keep_suggestion", json!({ "id": 7 }))), missing);
    assert_eq!(failure(invoke(&window, "discard_suggestion", json!({ "id": 7 }))), missing);
}

#[test]
fn suggestions_of_a_playbook_no_one_saved_fails_on_the_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let answer = invoke(&window, "suggestions", json!({ "playbook": "Nobody" }));
    assert_eq!(failure(answer), (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/playbook".to_owned())));
}
