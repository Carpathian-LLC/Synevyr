use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{HookAction, HookEvent, HookInfo};
use synevyr_testkit::TestDaemon;
use tauri::WebviewWindow;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use super::super::tests::{console, failure, invoke, save, workflow};

/// The hooks on `report`, through the command the Hooks tab calls.
fn listed(window: &WebviewWindow<MockRuntime>) -> Vec<HookInfo> {
    let answer = invoke(window, "hooks", json!({ "workflow": "report" })).unwrap();
    serde_json::from_value(answer).unwrap()
}

/// The Hooks tab's save of a hook on `report` that fires when a run finishes.
fn on_finish(action: &str, starts: Option<&str>) -> Value {
    json!({ "hook": { "workflow": "report", "event": "finished", "action": action, "starts": starts } })
}

#[test]
fn save_hook_lists_the_hook_on_its_workflow_and_remove_hook_deletes_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save(&window, workflow("report", "Draft"), None);
    let answer = invoke(&window, "save_hook", on_finish("notify", None)).unwrap();
    let saved: HookInfo = serde_json::from_value(answer).unwrap();
    assert_eq!((saved.hook.event, saved.hook.action), (HookEvent::Finished, HookAction::Notify));
    assert_eq!(listed(&window), std::slice::from_ref(&saved));
    invoke(&window, "remove_hook", json!({ "id": saved.id })).unwrap();
    assert_eq!(listed(&window), []);
}

#[test]
fn save_hook_that_starts_a_run_of_no_workflow_fails_on_the_starts_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save(&window, workflow("report", "Draft"), None);
    let answer = invoke(&window, "save_hook", on_finish("run", None));
    assert_eq!(failure(answer), (ErrorCode::INVALID_PARAMS.0, Some("/starts".to_owned())));
}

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
