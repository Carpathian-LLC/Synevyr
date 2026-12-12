use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use serde_json::json;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::WorkspaceInfo;
use synevyr_testkit::TestDaemon;
use tauri::async_runtime::block_on;
use tauri::test::{MockRuntime, mock_builder};
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::commands::logs::FileManager;
use crate::commands::tests::{console_on, failure, invoke};

/// A file manager that opens nothing and sends the test the folder.
#[expect(clippy::unnecessary_wraps, reason = "a `FileManager` is a function that returns a Result")]
fn record(app: &AppHandle<MockRuntime>, folder: &Path) -> Result<(), tauri_plugin_opener::Error> {
    app.state::<Sender<PathBuf>>().send(folder.to_owned()).unwrap();
    Ok(())
}

/// A console reaching `daemon` whose folders open with the recording file manager.
fn console(daemon: &TestDaemon) -> (WebviewWindow<MockRuntime>, Receiver<PathBuf>) {
    let (sent, opened) = mpsc::channel();
    let builder = mock_builder().manage(FileManager(record)).manage(sent);
    (console_on(daemon, builder), opened)
}

/// The workspaces the daemon lists, through the command the screen calls.
fn listed(window: &WebviewWindow<MockRuntime>) -> Vec<WorkspaceInfo> {
    serde_json::from_value(invoke(window, "workspaces", json!({})).unwrap()).unwrap()
}

/// Makes a workspace called `name` through the command the switcher calls.
fn made(window: &WebviewWindow<MockRuntime>, name: &str) -> WorkspaceInfo {
    let args = json!({ "name": name, "description": "" });
    serde_json::from_value(invoke(window, "create_workspace", args).unwrap()).unwrap()
}

#[test]
fn create_workspace_makes_one_that_workspaces_lists() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    assert_eq!(listed(&window), []);
    let atlas = made(&window, "Atlas");
    assert_eq!(listed(&window), [atlas]);
}

#[test]
fn rename_then_remove_workspace_change_what_workspaces_lists() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let atlas = made(&window, "Atlas");
    let args = json!({ "workspace": atlas.id, "name": "Shop" });
    invoke(&window, "rename_workspace", args).unwrap();
    assert_eq!(listed(&window).first().map(|info| info.name.clone()).as_deref(), Some("Shop"));
    invoke(&window, "remove_workspace", json!({ "workspace": atlas.id })).unwrap();
    assert_eq!(listed(&window), []);
}

#[test]
fn open_workspace_folder_opens_the_folder_the_daemon_lists_for_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, opened) = console(&daemon);
    let atlas = made(&window, "Atlas");
    invoke(&window, "open_workspace_folder", json!({ "workspace": atlas.id })).unwrap();
    assert_eq!(opened.recv().unwrap(), PathBuf::from(atlas.folder));
}

#[test]
fn open_workspace_folder_for_an_unknown_workspace_fails_on_the_workspace_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, opened) = console(&daemon);
    let answer = invoke(&window, "open_workspace_folder", json!({ "workspace": 9 }));
    let expected = (ErrorCode::WORKSPACE_NOT_FOUND.0, Some("/workspace".to_owned()));
    assert_eq!(failure(answer), expected);
    assert!(opened.try_recv().is_err(), "nothing opens");
}

#[test]
fn read_workspace_file_missing_fails_on_the_path_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let atlas = made(&window, "Atlas");
    let args = json!({ "workspace": atlas.id, "path": "notes.txt" });
    let answer = invoke(&window, "read_workspace_file", args);
    let expected = (ErrorCode::WORKSPACE_FILE_NOT_FOUND.0, Some("/path".to_owned()));
    assert_eq!(failure(answer), expected);
}

#[test]
fn save_make_and_move_workspace_paths_change_what_workspace_files_lists() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let id = made(&window, "Atlas").id;
    let saved = json!({ "workspace": id, "path": "plan.md", "text": "# Plan" });
    assert_eq!(invoke(&window, "save_workspace_file", saved).unwrap(), json!({"path": "plan.md"}));
    let folder = json!({ "workspace": id, "path": "old", "folder": true });
    invoke(&window, "make_workspace_path", folder).unwrap();
    let moved = json!({ "workspace": id, "path": "plan.md", "to": "old/plan.md" });
    invoke(&window, "move_workspace_path", moved).unwrap();
    let listing = invoke(&window, "workspace_files", json!({ "workspace": id })).unwrap();
    let files: Vec<&str> = listing["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["README.md", "old/plan.md"]);
    let taken = json!({ "workspace": id, "path": "old", "folder": true });
    let answer = invoke(&window, "make_workspace_path", taken);
    assert_eq!(failure(answer), (ErrorCode::INVALID_PARAMS.0, Some("/path".to_owned())));
}

#[test]
fn switch_skill_off_shows_on_the_workspace_and_on_takes_it_back() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let atlas = made(&window, "Atlas");
    let off = json!({ "name": "Plain language", "workspace": atlas.id, "on": false });
    invoke(&window, "switch_skill", off).unwrap();
    assert_eq!(listed(&window)[0].skills_off, ["Plain language"]);
    let on = json!({ "name": "Plain language", "workspace": atlas.id, "on": true });
    invoke(&window, "switch_skill", on).unwrap();
    assert!(listed(&window)[0].skills_off.is_empty());
}
