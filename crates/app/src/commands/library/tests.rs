use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::PlaybookInfo;
use synevyr_testkit::{TestDaemon, WORKSPACE};
use tauri::WebviewWindow;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use crate::commands::tests::{console, failure, invoke, make_workspace, save_playbook};

/// The playbook `name`, as the Playbooks screen lists it.
fn listed(window: &WebviewWindow<MockRuntime>, name: &str) -> PlaybookInfo {
    let all: Vec<PlaybookInfo> =
        serde_json::from_value(invoke(window, "playbooks", json!({})).unwrap()).unwrap();
    all.into_iter().find(|info| info.playbook.name == name).unwrap()
}

/// The console's copy of the Playbook Library's Researcher into the workspace [`WORKSPACE`].
fn copied(window: &WebviewWindow<MockRuntime>, copy: &str) -> Result<Value, Value> {
    let args = json!({ "name": "Researcher", "workspace": WORKSPACE, "copy": copy });
    invoke(window, "copy_playbook", args)
}

#[test]
fn copy_playbook_into_a_workspace_makes_a_copy_there_that_follows_the_library_one() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    make_workspace(&window);
    let copy: PlaybookInfo = serde_json::from_value(copied(&window, "Digger").unwrap()).unwrap();
    assert_eq!(copy.workspace, Some(WORKSPACE));
    assert_eq!(copy.copied_from.as_deref(), Some("Researcher"));
    assert!(!copy.behind);
    assert_eq!(listed(&window, "Digger"), copy);
}

#[test]
fn update_playbook_after_the_library_one_changes_brings_the_copy_level() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    make_workspace(&window);
    copied(&window, "Digger").unwrap();
    let mut spec = serde_json::to_value(listed(&window, "Researcher").playbook).unwrap();
    spec["description"] = json!("Finds sources and checks them twice.");
    save_playbook(&window, spec, Some("Researcher")).unwrap();
    assert!(listed(&window, "Digger").behind);
    let updated = invoke(&window, "update_playbook", json!({ "name": "Digger" })).unwrap();
    let updated: PlaybookInfo = serde_json::from_value(updated).unwrap();
    assert!(!updated.behind);
    assert_eq!(updated.playbook.description, "Finds sources and checks them twice.");
}

#[test]
fn copy_playbook_with_a_saved_name_fails_on_the_as_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    make_workspace(&window);
    let refused = failure(copied(&window, "Writer"));
    assert_eq!(refused, (ErrorCode::PLAYBOOK_EXISTS.0, Some("/as".to_owned())));
}

#[test]
fn update_playbook_of_a_playbook_that_copies_nothing_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let refused = failure(invoke(&window, "update_playbook", json!({ "name": "Writer" })));
    assert_eq!(refused, (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/name".to_owned())));
}
