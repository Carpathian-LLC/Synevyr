use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, ThreadId};

use serde_json::json;
use synevyr_protocol::Home;
use tauri::test::{MockRuntime, mock_builder};
use tauri::{AppHandle, Manager, WebviewWindow, generate_handler};

use super::FileManager;
use crate::commands::tests::{invoke, main_window};
use crate::error::NOT_FROM_THE_DAEMON;

/// The folder the recording file manager was asked to open, and the thread it was asked on.
type Opened = (PathBuf, ThreadId);

/// A file manager that opens nothing and sends the test the folder and the thread.
#[expect(clippy::unnecessary_wraps, reason = "a `FileManager` is a function that returns a Result")]
fn record(app: &AppHandle<MockRuntime>, folder: &Path) -> Result<(), tauri_plugin_opener::Error> {
    app.state::<Sender<Opened>>().send((folder.to_owned(), thread::current().id())).unwrap();
    Ok(())
}

/// A file manager the system can't start.
fn refuse(_: &AppHandle<MockRuntime>, _: &Path) -> Result<(), tauri_plugin_opener::Error> {
    Err(tauri_plugin_opener::Error::Io(io::Error::other("no file manager is set")))
}

/// The main window of a mock app with `home`, whose folders open with `file_manager`.
fn window(
    home: &Home,
    file_manager: FileManager<MockRuntime>,
) -> (WebviewWindow<MockRuntime>, Receiver<Opened>) {
    let (sent, opened) = mpsc::channel();
    let builder = mock_builder().manage(home.clone()).manage(file_manager).manage(sent);
    (main_window(builder.invoke_handler(generate_handler![super::open_logs_folder])), opened)
}

#[test]
fn open_logs_folder_opens_the_home_folder_that_holds_both_logs() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path());
    let (window, opened) = window(&home, FileManager(record));
    invoke(&window, "open_logs_folder", json!({})).unwrap();
    let (opened, _) = opened.recv().unwrap();
    assert_eq!(home.model_log().parent(), Some(opened.as_path()));
    assert_eq!(home.daemon_log().parent(), Some(opened.as_path()));
}

/// A synchronous command runs on the thread that hands it the window's call, which in the app
/// is the main thread, so a file manager call there freezes the window until the system returns.
#[test]
fn open_logs_folder_calls_the_file_manager_off_the_thread_the_window_calls_on() {
    let folder = tempfile::tempdir().unwrap();
    let (window, opened) = window(&Home::at(folder.path()), FileManager(record));
    invoke(&window, "open_logs_folder", json!({})).unwrap();
    let (_, called_on) = opened.recv().unwrap();
    assert_ne!(called_on, thread::current().id());
}

#[test]
fn open_logs_folder_the_system_cant_open_names_the_folder_to_open_yourself() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path());
    let (window, _) = window(&home, FileManager(refuse));
    let error = invoke(&window, "open_logs_folder", json!({})).unwrap_err();
    let message = format!(
        "Synevyr couldn't open {} in your file manager (no file manager is set). Open that \
         folder yourself.",
        home.root().display()
    );
    assert_eq!(error, json!({ "code": NOT_FROM_THE_DAEMON, "message": message }));
}
