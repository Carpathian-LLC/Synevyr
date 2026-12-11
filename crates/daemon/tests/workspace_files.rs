//! Conformance: a person edits a workspace's files from the app. They save text to a file,
//! make an empty file or folder, move or rename one, and delete a file or a whole folder. No
//! path reaches outside the workspace's folder, by `..`, from the top of the disk, or through a
//! link.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::fs;
use std::path::Path;

use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    MakeWorkspacePathParams, MoveWorkspacePathParams, SaveWorkspaceFileParams, WorkspaceFileParams,
    WorkspaceFilesResult, WorkspaceParams,
};
use synevyr_testkit::{TestDaemon, WORKSPACE, at, make_workspace, refusal};

/// An id no workspace has.
const UNKNOWN: u64 = 99;

/// A daemon with the workspace [`WORKSPACE`], a client of it, and the workspace's folder.
async fn started() -> (TestDaemon, Client, String) {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    let workspaces = client.workspaces().await.unwrap().workspaces;
    let folder = workspaces.into_iter().find(|info| info.id == WORKSPACE).unwrap().folder;
    (daemon, client, folder)
}

fn save(workspace: u64, path: &str, text: &str) -> SaveWorkspaceFileParams {
    SaveWorkspaceFileParams { workspace, path: path.into(), text: text.into() }
}

fn make(workspace: u64, path: &str, folder: bool) -> MakeWorkspacePathParams {
    MakeWorkspacePathParams { workspace, path: path.into(), folder }
}

fn moved(workspace: u64, path: &str, to: &str) -> MoveWorkspacePathParams {
    MoveWorkspacePathParams { workspace, path: path.into(), to: to.into() }
}

fn file(workspace: u64, path: &str) -> WorkspaceFileParams {
    WorkspaceFileParams { workspace, path: path.into() }
}

async fn listing(client: &mut Client) -> WorkspaceFilesResult {
    client.workspace_files(&WorkspaceParams { workspace: WORKSPACE }).await.unwrap()
}

async fn paths(client: &mut Client) -> Vec<String> {
    listing(client).await.files.into_iter().map(|file| file.path).collect()
}

async fn text(client: &mut Client, path: &str) -> Option<String> {
    client.read_workspace_file(&file(WORKSPACE, path)).await.unwrap().text
}

#[tokio::test]
async fn workspace_files_lists_every_folder_with_empty_ones() {
    let (_daemon, mut client, _folder) = started().await;
    assert_eq!(listing(&mut client).await.folders, ["files", "notes"]);
}

#[tokio::test]
async fn workspace_save_makes_the_file_and_its_folders_then_replaces_its_text() {
    let (_daemon, mut client, _folder) = started().await;
    let saved = client.save_workspace_file(&save(WORKSPACE, "src/app.py", "print(1)\n")).await;
    assert_eq!(saved.unwrap().path, "src/app.py");
    let saved = client.save_workspace_file(&save(WORKSPACE, "SRC/app.py", "print(2)\n")).await;
    assert_eq!(saved.unwrap().path, "src/app.py");
    assert_eq!(text(&mut client, "src/app.py").await.as_deref(), Some("print(2)\n"));
    assert_eq!(listing(&mut client).await.folders, ["files", "notes", "src"]);
}

#[tokio::test]
async fn workspace_save_refuses_each_wrong_param_at_its_pointer_and_writes_nothing() {
    let (daemon, mut client, _folder) = started().await;
    let too_big = "a".repeat(2 << 20);
    let cases = [
        (save(WORKSPACE, "../outside.txt", "x"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (save(WORKSPACE, "/etc/outside.txt", "x"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (save(WORKSPACE, "notes", "x"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (save(WORKSPACE, "big.txt", &too_big), at(ErrorCode::INVALID_PARAMS, "/path")),
        (save(UNKNOWN, "a.txt", "x"), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace")),
    ];
    for (params, expected) in cases {
        let path = params.path.clone();
        assert_eq!(refusal(client.save_workspace_file(&params).await), expected, "{path}");
    }
    assert_eq!(paths(&mut client).await, ["README.md"]);
    assert!(!daemon.home().workspaces().join("outside.txt").exists());
}

#[tokio::test]
async fn workspace_make_adds_an_empty_file_or_folder_and_refuses_a_path_in_use() {
    let (_daemon, mut client, _folder) = started().await;
    let made = client.make_workspace_path(&make(WORKSPACE, "drafts/plan.md", false)).await;
    assert_eq!(made.unwrap().path, "drafts/plan.md");
    client.make_workspace_path(&make(WORKSPACE, "notes/2026", true)).await.unwrap();
    assert_eq!(text(&mut client, "drafts/plan.md").await.as_deref(), Some(""));
    assert_eq!(listing(&mut client).await.folders, ["drafts", "files", "notes", "notes/2026"]);
    let cases = [
        (make(WORKSPACE, "readme.md", false), at(ErrorCode::INVALID_PARAMS, "/path")),
        (make(WORKSPACE, "Notes", true), at(ErrorCode::INVALID_PARAMS, "/path")),
        (make(WORKSPACE, "../outside", true), at(ErrorCode::INVALID_PARAMS, "/path")),
        (make(UNKNOWN, "a.md", false), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace")),
    ];
    for (params, expected) in cases {
        let path = params.path.clone();
        assert_eq!(refusal(client.make_workspace_path(&params).await), expected, "{path}");
    }
}

#[tokio::test]
async fn workspace_move_renames_a_file_and_moves_a_folder_with_everything_in_it() {
    let (_daemon, mut client, _folder) = started().await;
    client.save_workspace_file(&save(WORKSPACE, "notes/a.md", "kept")).await.unwrap();
    let renamed = client.move_workspace_path(&moved(WORKSPACE, "notes/a.md", "notes/A.md")).await;
    assert_eq!(renamed.unwrap().path, "notes/A.md");
    let folder = client.move_workspace_path(&moved(WORKSPACE, "notes", "files/old")).await;
    assert_eq!(folder.unwrap().path, "files/old");
    assert_eq!(paths(&mut client).await, ["README.md", "files/old/A.md"]);
    assert_eq!(text(&mut client, "files/old/a.md").await.as_deref(), Some("kept"));
}

#[tokio::test]
async fn workspace_move_refuses_each_wrong_param_at_its_pointer_and_moves_nothing() {
    let (_daemon, mut client, _folder) = started().await;
    client.save_workspace_file(&save(WORKSPACE, "notes/a.md", "kept")).await.unwrap();
    let cases = [
        (moved(WORKSPACE, "notes/a.md", "README.md"), at(ErrorCode::INVALID_PARAMS, "/to")),
        (moved(WORKSPACE, "notes", "notes/inner"), at(ErrorCode::INVALID_PARAMS, "/to")),
        (moved(WORKSPACE, "notes/a.md", "../a.md"), at(ErrorCode::INVALID_PARAMS, "/to")),
        (moved(WORKSPACE, "../a.md", "b.md"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (moved(WORKSPACE, "/etc/hosts", "hosts"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (moved(WORKSPACE, "gone.md", "here.md"), at(ErrorCode::WORKSPACE_FILE_NOT_FOUND, "/path")),
        (moved(UNKNOWN, "a.md", "b.md"), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace")),
    ];
    for (params, expected) in cases {
        let to = params.to.clone();
        assert_eq!(refusal(client.move_workspace_path(&params).await), expected, "{to}");
    }
    assert_eq!(paths(&mut client).await, ["README.md", "notes/a.md"]);
}

#[tokio::test]
async fn workspace_delete_of_a_folder_removes_everything_in_it_and_keeps_the_rest() {
    let (_daemon, mut client, _folder) = started().await;
    client.save_workspace_file(&save(WORKSPACE, "files/q3/report.md", "x")).await.unwrap();
    client.save_workspace_file(&save(WORKSPACE, "files/keep.md", "x")).await.unwrap();
    client.delete_workspace_file(&file(WORKSPACE, "files/Q3")).await.unwrap();
    assert_eq!(paths(&mut client).await, ["README.md", "files/keep.md"]);
    assert_eq!(listing(&mut client).await.folders, ["files", "notes"]);
}

#[cfg(unix)]
#[tokio::test]
async fn workspace_file_methods_never_follow_a_link_out_of_the_workspace() {
    let (_daemon, mut client, folder) = started().await;
    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.txt"), "secret").unwrap();
    std::os::unix::fs::symlink(&outside, Path::new(&folder).join("out")).unwrap();
    client.save_workspace_file(&save(WORKSPACE, "a.md", "x")).await.unwrap();
    let invalid = at(ErrorCode::INVALID_PARAMS, "/path");
    let saved = client.save_workspace_file(&save(WORKSPACE, "out/secret.txt", "gone")).await;
    assert_eq!(refusal(saved), invalid);
    let made = client.make_workspace_path(&make(WORKSPACE, "out/new", true)).await;
    assert_eq!(refusal(made), invalid);
    let into = client.move_workspace_path(&moved(WORKSPACE, "a.md", "out/a.md")).await;
    assert_eq!(refusal(into), at(ErrorCode::INVALID_PARAMS, "/to"));
    let from = client.move_workspace_path(&moved(WORKSPACE, "out/secret.txt", "b.md")).await;
    assert_eq!(refusal(from), invalid);
    assert_eq!(refusal(client.delete_workspace_file(&file(WORKSPACE, "out")).await), invalid);
    let deleted = client.delete_workspace_file(&file(WORKSPACE, "out/secret.txt")).await;
    assert_eq!(refusal(deleted), invalid);
    assert_eq!(fs::read_to_string(outside.join("secret.txt")).unwrap(), "secret");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}
