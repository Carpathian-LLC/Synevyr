//! Conformance: the workspaces a person makes, one for each project. They make, list, rename
//! and remove them, see the files in one, read a file, delete one and clear one out. A chat
//! names the workspace it works in, and its model writes and runs code in that folder only.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::fs;
use std::future::pending;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ChatMessage, CompleteParams, CreateWorkspaceParams, MAX_SHOWN_BYTES, PlaybookSpec,
    RenameWorkspaceParams, Role, RunPlaybookParams, SavePlaybookParams, WorkspaceFileParams,
    WorkspaceInfo, WorkspaceParams,
};
use synevyr_testkit::{
    Reply, TestDaemon, WORKSPACE, at, call, connected_daemon, make_workspace, model_play,
    playbook_of, refusal, results_sent, run_of,
};

/// An id no workspace has.
const UNKNOWN: u64 = 99;

/// A daemon with the workspace [`WORKSPACE`], called Project, and a client of it.
async fn started() -> (TestDaemon, Client) {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    (daemon, client)
}

fn named(name: &str, description: &str) -> CreateWorkspaceParams {
    CreateWorkspaceParams { name: name.into(), description: description.into() }
}

fn renamed(workspace: u64, name: &str) -> RenameWorkspaceParams {
    RenameWorkspaceParams { workspace, name: name.into() }
}

fn file(workspace: u64, path: &str) -> WorkspaceFileParams {
    WorkspaceFileParams { workspace, path: path.into() }
}

/// The workspace with id `workspace`, as `workspace.list` shows it.
async fn listed(client: &mut Client, workspace: u64) -> WorkspaceInfo {
    let workspaces = client.workspaces().await.unwrap().workspaces;
    workspaces.into_iter().find(|info| info.id == workspace).unwrap()
}

/// Puts `text` in the file at `path` in `folder`, as a run of code would.
fn put(folder: &str, path: &str, text: &[u8]) -> PathBuf {
    let at = Path::new(folder).join(path);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(&at, text).unwrap();
    at
}

async fn paths(client: &mut Client, workspace: u64) -> Vec<String> {
    let files = client.workspace_files(&WorkspaceParams { workspace }).await.unwrap().files;
    files.into_iter().map(|file| file.path).collect()
}

#[tokio::test]
async fn workspace_list_of_a_new_daemon_is_empty_and_makes_no_folder() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.workspaces().await.unwrap().workspaces, []);
    assert!(!daemon.home().workspaces().exists());
}

#[tokio::test]
async fn workspace_create_lays_the_folder_out_like_a_repository_and_list_shows_it_by_name() {
    let (daemon, mut client) = started().await;
    let made = client.create_workspace(&named("Atlas", "The shop's website.")).await.unwrap();
    assert_eq!((made.id, made.name.as_str()), (WORKSPACE + 1, "Atlas"));
    assert_eq!(made.description, "The shop's website.");
    let folder = daemon.home().workspaces().join(made.id.to_string());
    assert_eq!(Path::new(&made.folder), folder);
    assert!(folder.join("files").is_dir() && folder.join("notes").is_dir());
    let readme = fs::read_to_string(folder.join("README.md")).unwrap();
    assert!(readme.starts_with("# Atlas\n\nThe shop's website.\n\n"), "{readme}");
    assert_eq!(paths(&mut client, made.id).await, ["README.md"]);
    let every = client.workspaces().await.unwrap().workspaces;
    let names: Vec<&str> = every.iter().map(|info| info.name.as_str()).collect();
    assert_eq!(names, ["Atlas", "Project"]);
}

#[tokio::test]
async fn workspace_create_refuses_a_bad_or_taken_name_and_a_bad_description_at_the_field() {
    let (_daemon, mut client) = started().await;
    let cases = [
        (named("", ""), at(ErrorCode::INVALID_PARAMS, "/name")),
        (named("Two\nlines", ""), at(ErrorCode::INVALID_PARAMS, "/name")),
        (named("Site", "Two\nlines"), at(ErrorCode::INVALID_PARAMS, "/description")),
        (named("Project", ""), at(ErrorCode::WORKSPACE_EXISTS, "/name")),
    ];
    for (params, expected) in cases {
        let name = params.name.clone();
        assert_eq!(refusal(client.create_workspace(&params).await), expected, "{name}");
    }
    assert_eq!(client.workspaces().await.unwrap().workspaces.len(), 1);
}

#[tokio::test]
async fn workspace_rename_gives_the_new_name_and_its_readme_the_new_heading() {
    let (_daemon, mut client) = started().await;
    client.rename_workspace(&renamed(WORKSPACE, "Shop")).await.unwrap();
    let shop = listed(&mut client, WORKSPACE).await;
    assert_eq!(shop.name, "Shop");
    let readme = fs::read_to_string(Path::new(&shop.folder).join("README.md")).unwrap();
    assert!(readme.starts_with("# Shop\n"), "{readme}");
}

#[tokio::test]
async fn workspace_rename_refuses_each_wrong_param_at_its_pointer() {
    let (_daemon, mut client) = started().await;
    client.create_workspace(&named("Atlas", "")).await.unwrap();
    let cases = [
        (renamed(UNKNOWN, "Shop"), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace")),
        (renamed(WORKSPACE, "Atlas"), at(ErrorCode::WORKSPACE_EXISTS, "/name")),
        (renamed(WORKSPACE, " "), at(ErrorCode::INVALID_PARAMS, "/name")),
    ];
    for (params, expected) in cases {
        assert_eq!(refusal(client.rename_workspace(&params).await), expected, "{}", params.name);
    }
    assert_eq!(listed(&mut client, WORKSPACE).await.name, "Project");
}

#[tokio::test]
async fn workspace_remove_deletes_its_folder_and_an_unknown_id_is_not_found() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "files/notes.txt", b"hello");
    client.remove_workspace(&WorkspaceParams { workspace: WORKSPACE }).await.unwrap();
    assert_eq!(client.workspaces().await.unwrap().workspaces, []);
    assert!(!Path::new(&project.folder).exists());
    let again = client.remove_workspace(&WorkspaceParams { workspace: WORKSPACE }).await;
    assert_eq!(refusal(again), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
}

#[tokio::test]
async fn workspace_list_counts_the_files_each_workspace_holds_and_their_bytes() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "files/notes.txt", b"hello");
    put(&project.folder, "data/rows.csv", b"a,b\n");
    let counted = listed(&mut client, WORKSPACE).await;
    assert_eq!((counted.files, counted.bytes, counted.more), (3, project.bytes + 9, false));
}

#[tokio::test]
async fn workspace_files_lists_each_file_by_path_with_its_size_and_time() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "files/b.txt", b"two");
    put(&project.folder, "a/c.py", b"print(1)\n");
    let listing = client.workspace_files(&WorkspaceParams { workspace: WORKSPACE }).await;
    let listing = listing.unwrap();
    assert!(!listing.truncated);
    let shown: Vec<&str> = listing.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(shown, ["README.md", "a/c.py", "files/b.txt"]);
    assert_eq!(listing.files[1].bytes, 9);
    assert!(listing.files.iter().all(|file| file.modified_at > 0));
    let unknown = client.workspace_files(&WorkspaceParams { workspace: UNKNOWN }).await;
    assert_eq!(refusal(unknown), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
}

#[tokio::test]
async fn workspace_read_returns_the_text_by_its_name_on_disk_or_none_for_bytes() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "Report.md", b"# Findings\n");
    put(&project.folder, "chart.png", &[0x89, 0x50, 0x4e, 0x47, 0xff]);
    let read = client.read_workspace_file(&file(WORKSPACE, "report.md")).await.unwrap();
    assert_eq!(read.path, "Report.md");
    assert_eq!(
        (read.bytes, read.text.as_deref(), read.truncated),
        (11, Some("# Findings\n"), false)
    );
    let image = client.read_workspace_file(&file(WORKSPACE, "chart.png")).await.unwrap();
    assert_eq!((image.bytes, image.text), (5, None));
}

#[tokio::test]
async fn workspace_read_of_a_long_file_stops_at_the_most_it_shows_and_says_so() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "long.txt", "a".repeat(MAX_SHOWN_BYTES + 10).as_bytes());
    let read = client.read_workspace_file(&file(WORKSPACE, "long.txt")).await.unwrap();
    let bytes = u64::try_from(MAX_SHOWN_BYTES + 10).unwrap();
    assert_eq!(
        (read.bytes, read.text.unwrap().len(), read.truncated),
        (bytes, MAX_SHOWN_BYTES, true)
    );
}

#[tokio::test]
async fn workspace_read_refuses_each_wrong_param_at_its_pointer() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "notes.txt", b"kept");
    let cases = [
        (file(WORKSPACE, "missing.txt"), at(ErrorCode::WORKSPACE_FILE_NOT_FOUND, "/path")),
        (file(WORKSPACE, "../state.db"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(WORKSPACE, "/etc/hosts"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(WORKSPACE, "C:/Windows/win.ini"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(WORKSPACE, "NUL"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(UNKNOWN, "notes.txt"), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace")),
    ];
    for (params, expected) in cases {
        let path = params.path.clone();
        assert_eq!(refusal(client.read_workspace_file(&params).await), expected, "{path}");
    }
}

#[tokio::test]
async fn workspace_delete_removes_the_file_and_keeps_the_folder_it_was_in() {
    let (_daemon, mut client) = started().await;
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "out/q3/report.txt", b"done");
    client.delete_workspace_file(&file(WORKSPACE, "OUT/q3/report.txt")).await.unwrap();
    assert_eq!(paths(&mut client, WORKSPACE).await, ["README.md"]);
    assert!(Path::new(&project.folder).join("out/q3").is_dir());
}

#[tokio::test]
async fn workspace_delete_refuses_each_wrong_param_at_its_pointer_and_deletes_nothing() {
    let (_daemon, mut client) = started().await;
    let cases = [
        (file(WORKSPACE, "missing.txt"), at(ErrorCode::WORKSPACE_FILE_NOT_FOUND, "/path")),
        (file(WORKSPACE, "../README.md"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(UNKNOWN, "README.md"), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace")),
    ];
    for (params, expected) in cases {
        assert_eq!(refusal(client.delete_workspace_file(&params).await), expected);
    }
    assert_eq!(paths(&mut client, WORKSPACE).await, ["README.md"]);
}

#[tokio::test]
async fn workspace_clear_lays_one_workspace_out_as_new_and_leaves_the_others() {
    let (_daemon, mut client) = started().await;
    let atlas = client.create_workspace(&named("Atlas", "")).await.unwrap();
    let project = listed(&mut client, WORKSPACE).await;
    put(&project.folder, "files/a/b.txt", b"project");
    put(&atlas.folder, "files/c.txt", b"atlas");
    client.clear_workspace(&WorkspaceParams { workspace: WORKSPACE }).await.unwrap();
    assert_eq!(paths(&mut client, WORKSPACE).await, ["README.md"]);
    assert!(Path::new(&project.folder).join("files").is_dir());
    assert_eq!(paths(&mut client, atlas.id).await, ["README.md", "files/c.txt"]);
    let unknown = client.clear_workspace(&WorkspaceParams { workspace: UNKNOWN }).await;
    assert_eq!(refusal(unknown), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
}

fn ask(workspace: Option<u64>) -> CompleteParams {
    let message = ChatMessage { role: Role::User, content: "Count the rows.".into(), echo: None };
    CompleteParams {
        model: None,
        messages: vec![message],
        playbook: Some("Analyst".into()),
        conversation: None,
        workspace,
    }
}

/// A playbook called Analyst that offers `workspace.write` and `code.run`.
fn analyst() -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: "Analyst".into(),
        description: String::new(),
        category: String::new(),
        instructions: "Show your working.".into(),
        skills: vec![],
        tools: vec!["workspace.write".into(), "code.run".into()],
        preauthorized: vec![],
        model: None,
        plays: vec![],
    };
    SavePlaybookParams { playbook, replaces: None, workspace: None }
}

#[tokio::test]
async fn session_complete_without_a_workspace_or_with_an_unknown_one_is_refused_at_the_workspace() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.save_playbook(&analyst()).await.unwrap();
    let missing = client.complete(&ask(None), |_| {}, pending()).await;
    assert_eq!(refusal(missing), at(ErrorCode::INVALID_PARAMS, "/workspace"));
    let unknown = client.complete(&ask(Some(UNKNOWN)), |_| {}, pending()).await;
    assert_eq!(refusal(unknown), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
    assert_eq!(fake.completions().len(), 0, "a refused chat reached the model");
}

#[tokio::test]
async fn playbook_run_in_an_unknown_workspace_is_refused_at_the_workspace_and_starts_nothing() {
    let (_daemon, mut client) = started().await;
    let playbook = playbook_of("w", &[], vec![model_play("Work", "Work.")]);
    client.save_playbook(&playbook).await.unwrap();
    let params = RunPlaybookParams { workspace: Some(UNKNOWN), ..run_of("w", "x") };
    let refused = refusal(client.run_playbook(&params).await);
    assert_eq!(refused, at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
    assert_eq!(client.runs(None, None).await.unwrap().runs, []);
}

/// What a tool result sent back to the model says, as JSON.
fn parsed(result: &str) -> Value {
    serde_json::from_str(result).unwrap()
}

#[tokio::test]
async fn session_complete_code_run_writes_in_the_chats_workspace_and_returns_what_it_printed() {
    let code = "open('rows.txt', 'w').write('a\\nb\\n')\nprint(len(open('rows.txt').readlines()))";
    let calls = vec![
        call("workspace_write", json!({ "path": "files/input.txt", "text": "x" })),
        call("code_run", json!({ "code": code })),
    ];
    let reply = Reply::calls_then_answers(calls, "Two rows.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    client.save_playbook(&analyst()).await.unwrap();
    let atlas = client.create_workspace(&named("Atlas", "")).await.unwrap();
    let answered = client.complete(&ask(Some(atlas.id)), |_| {}, pending()).await.unwrap();
    assert_eq!(answered.text, "Two rows.");
    let sent = results_sent(fake.completions().last().unwrap());
    let ran = parsed(sent.last().unwrap());
    assert_eq!(
        (&ran["ending"], &ran["exit_code"], &ran["stdout"]),
        (&json!("exited"), &json!(0), &json!("2\n"))
    );
    assert_eq!(paths(&mut client, atlas.id).await, ["README.md", "files/input.txt", "rows.txt"]);
    assert_eq!(paths(&mut client, WORKSPACE).await, ["README.md"]);
}
