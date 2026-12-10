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

#[test]
fn workspaces_lists_the_general_workspace_first() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    assert_eq!(listed(&window).first().map(|workspace| workspace.playbook.clone()), Some(None));
}

#[test]
fn open_workspace_folder_opens_the_folder_the_daemon_lists_for_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, opened) = console(&daemon);
    let general = listed(&window).remove(0);
    invoke(&window, "open_workspace_folder", json!({})).unwrap();
    assert_eq!(opened.recv().unwrap(), PathBuf::from(general.folder));
}

#[test]
fn open_workspace_folder_for_an_unknown_playbook_fails_on_the_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, opened) = console(&daemon);
    let answer = invoke(&window, "open_workspace_folder", json!({ "playbook": "Nobody" }));
    assert_eq!(failure(answer), (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/playbook".to_owned())));
    assert!(opened.try_recv().is_err(), "nothing opens");
}

#[test]
fn read_workspace_file_missing_fails_on_the_path_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let answer = invoke(&window, "read_workspace_file", json!({ "path": "notes.txt" }));
    let expected = (ErrorCode::WORKSPACE_FILE_NOT_FOUND.0, Some("/path".to_owned()));
    assert_eq!(failure(answer), expected);
}
