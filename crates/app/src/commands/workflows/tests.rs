use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{RunSummary, WorkflowInfo};
use synevyr_testkit::{TestDaemon, WORKSPACE};
use tauri::WebviewWindow;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use crate::commands::tests::{console, failure, invoke, make_workspace};

/// A console with the workspace [`WORKSPACE`] made.
fn workspace_console(daemon: &TestDaemon) -> WebviewWindow<MockRuntime> {
    let window = console(daemon);
    make_workspace(&window);
    window
}

/// The workflow `Review` as the canvas sends it: the starter Writer, then a wait for an OK,
/// joined by an arrow taken when the answer mentions `draft`.
fn review() -> Value {
    json!({
        "name": "Review",
        "description": "Write it, then check it.",
        "boxes": [
            { "id": 0, "kind": "playbook", "playbook": "Writer", "x": 40, "y": 60 },
            { "id": 1, "kind": "wait", "x": 320, "y": 60 },
        ],
        "arrows": [{ "from": 0, "to": 1, "rules": [{ "kind": "answer_mentions", "words": "draft" }] }],
    })
}

/// The console's save of `workflow` in [`WORKSPACE`], the workflow's fields beside the
/// workspace's id.
fn save(window: &WebviewWindow<MockRuntime>, workflow: &Value) -> Result<Value, Value> {
    let mut save = workflow.clone();
    save["workspace"] = json!(WORKSPACE);
    invoke(window, "save_workflow", json!({ "save": save }))
}

/// The workflows in [`WORKSPACE`], as the Workflows screen lists them.
fn listed(window: &WebviewWindow<MockRuntime>) -> Vec<WorkflowInfo> {
    let answer = invoke(window, "workflows", json!({ "workspace": WORKSPACE })).unwrap();
    serde_json::from_value(answer).unwrap()
}

#[test]
fn save_workflow_then_workflows_lists_it_with_its_boxes_places_and_arrows() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = workspace_console(&daemon);
    save(&window, &review()).unwrap();
    let listed = listed(&window);
    assert_eq!(listed.len(), 1);
    assert_eq!(serde_json::to_value(&listed[0].workflow).unwrap(), review());
}

#[test]
fn remove_workflow_takes_it_off_the_list() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = workspace_console(&daemon);
    save(&window, &review()).unwrap();
    let args = json!({ "workspace": WORKSPACE, "name": "Review" });
    invoke(&window, "remove_workflow", args).unwrap();
    assert_eq!(listed(&window), Vec::<WorkflowInfo>::new());
}

#[test]
fn remove_playbook_a_workflow_runs_fails_on_the_name_field_naming_the_workflow() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = workspace_console(&daemon);
    save(&window, &review()).unwrap();
    let error = invoke(&window, "remove_playbook", json!({ "name": "Writer" })).unwrap_err();
    assert!(error["message"].as_str().unwrap().contains("Review"), "{error}");
    assert_eq!(failure(Err(error)), (ErrorCode::PLAYBOOK_IN_USE.0, Some("/name".to_owned())));
}

#[test]
fn run_workflow_starts_a_run_that_names_the_workflow() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = workspace_console(&daemon);
    let waits = json!({ "name": "Hold", "boxes": [{ "id": 0, "kind": "wait", "x": 0, "y": 0 }] });
    save(&window, &waits).unwrap();
    let run =
        json!({ "workspace": WORKSPACE, "workflow": "Hold", "input": "x", "automatic": true });
    let started = invoke(&window, "run_workflow", json!({ "run": run })).unwrap();
    let started: RunSummary = serde_json::from_value(started).unwrap();
    assert_eq!(started.workflow.as_deref(), Some("Hold"));
}

#[test]
fn run_workflow_no_one_saved_fails_on_the_workflow_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = workspace_console(&daemon);
    let run = json!({ "workspace": WORKSPACE, "workflow": "Hold", "input": "x" });
    let refused = invoke(&window, "run_workflow", json!({ "run": run }));
    assert_eq!(failure(refused), (ErrorCode::WORKFLOW_NOT_FOUND.0, Some("/workflow".to_owned())));
}
