//! Conformance: the workspaces models keep files and run code in. A person lists them, sees
//! the files in one, reads a file, deletes one and clears a workspace out; a model writes and
//! runs code in the workspace of the answer's playbook, or the general one without a playbook.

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
    ChatMessage, CompleteParams, MAX_SHOWN_BYTES, PlaybookSpec, Role, SavePlaybookParams,
    WorkspaceFileParams, WorkspaceInfo, WorkspaceParams,
};
use synevyr_testkit::{Reply, TestDaemon, at, call, connected_daemon, refusal, results_sent};

/// A playbook called `name` that offers `tools`.
fn playbook(name: &str, tools: &[&str]) -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: name.into(),
        description: String::new(),
        category: String::new(),
        instructions: "Show your working.".into(),
        skills: vec![],
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        preauthorized: vec![],
        model: None,
    };
    SavePlaybookParams { playbook, replaces: None }
}

fn of(playbook: Option<&str>) -> WorkspaceParams {
    WorkspaceParams { playbook: playbook.map(str::to_owned) }
}

fn file(playbook: Option<&str>, path: &str) -> WorkspaceFileParams {
    WorkspaceFileParams { playbook: playbook.map(str::to_owned), path: path.into() }
}

/// A daemon with a playbook called Analyst, and a client of it.
async fn started() -> (TestDaemon, Client) {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_playbook(&playbook("Analyst", &[])).await.unwrap();
    (daemon, client)
}

/// The workspace of `playbook`, or the general one, as `workspace.list` shows it.
async fn listed(client: &mut Client, playbook: Option<&str>) -> WorkspaceInfo {
    let workspaces = client.workspaces().await.unwrap().workspaces;
    workspaces.into_iter().find(|workspace| workspace.playbook.as_deref() == playbook).unwrap()
}

/// Puts `text` in the file at `path` in `folder`, as a run of code would.
fn put(folder: &str, path: &str, text: &[u8]) -> PathBuf {
    let at = Path::new(folder).join(path);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(&at, text).unwrap();
    at
}

async fn paths(client: &mut Client, playbook: Option<&str>) -> Vec<String> {
    let files = client.workspace_files(&of(playbook)).await.unwrap().files;
    files.into_iter().map(|file| file.path).collect()
}

#[tokio::test]
async fn workspace_list_shows_the_general_workspace_first_then_each_playbooks_by_name() {
    let (daemon, mut client) = started().await;
    let workspaces = client.workspaces().await.unwrap().workspaces;
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let named: Vec<Option<String>> = playbooks.into_iter().map(|p| Some(p.playbook.name)).collect();
    let shown: Vec<Option<String>> = workspaces.iter().map(|w| w.playbook.clone()).collect();
    assert_eq!(shown, [vec![None], named].concat());
    let general = &workspaces[0];
    assert_eq!(Path::new(&general.folder), daemon.home().workspaces().join("general"));
    assert_eq!((general.files, general.bytes, general.more), (0, 0, false));
    let analyst = listed(&mut client, Some("Analyst")).await;
    assert!(Path::new(&analyst.folder).starts_with(daemon.home().workspaces()));
    assert_ne!(analyst.folder, general.folder);
}

#[tokio::test]
async fn workspace_list_counts_the_files_each_workspace_holds_and_their_bytes() {
    let (_daemon, mut client) = started().await;
    let analyst = listed(&mut client, Some("Analyst")).await;
    put(&analyst.folder, "notes.txt", b"hello");
    put(&analyst.folder, "data/rows.csv", b"a,b\n");
    let counted = listed(&mut client, Some("Analyst")).await;
    assert_eq!((counted.files, counted.bytes, counted.more), (2, 9, false));
    assert_eq!(listed(&mut client, None).await.files, 0);
}

#[tokio::test]
async fn workspace_files_lists_each_file_by_path_with_its_size_and_time() {
    let (_daemon, mut client) = started().await;
    let general = listed(&mut client, None).await;
    put(&general.folder, "b.txt", b"two");
    put(&general.folder, "a/c.py", b"print(1)\n");
    let listing = client.workspace_files(&of(None)).await.unwrap();
    assert!(!listing.truncated);
    let shown: Vec<(&str, u64)> =
        listing.files.iter().map(|file| (file.path.as_str(), file.bytes)).collect();
    assert_eq!(shown, [("a/c.py", 9), ("b.txt", 3)]);
    assert!(listing.files.iter().all(|file| file.modified_at > 0));
    assert_eq!(paths(&mut client, Some("Analyst")).await, Vec::<String>::new());
}

#[tokio::test]
async fn workspace_files_of_a_playbook_no_one_saved_is_not_found_at_the_playbook() {
    let (_daemon, mut client) = started().await;
    let unknown = client.workspace_files(&of(Some("Poet"))).await;
    assert_eq!(refusal(unknown), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook"));
}

#[tokio::test]
async fn workspace_read_returns_the_text_by_its_name_on_disk_or_none_for_bytes() {
    let (_daemon, mut client) = started().await;
    let analyst = listed(&mut client, Some("Analyst")).await;
    put(&analyst.folder, "Report.md", b"# Findings\n");
    put(&analyst.folder, "chart.png", &[0x89, 0x50, 0x4e, 0x47, 0xff]);
    let read = client.read_workspace_file(&file(Some("Analyst"), "report.md")).await.unwrap();
    assert_eq!(read.path, "Report.md");
    assert_eq!(
        (read.bytes, read.text.as_deref(), read.truncated),
        (11, Some("# Findings\n"), false)
    );
    let image = client.read_workspace_file(&file(Some("Analyst"), "chart.png")).await.unwrap();
    assert_eq!((image.bytes, image.text), (5, None));
}

#[tokio::test]
async fn workspace_read_of_a_long_file_stops_at_the_most_it_shows_and_says_so() {
    let (_daemon, mut client) = started().await;
    let general = listed(&mut client, None).await;
    put(&general.folder, "long.txt", "a".repeat(MAX_SHOWN_BYTES + 10).as_bytes());
    let read = client.read_workspace_file(&file(None, "long.txt")).await.unwrap();
    let bytes = u64::try_from(MAX_SHOWN_BYTES + 10).unwrap();
    assert_eq!(
        (read.bytes, read.text.unwrap().len(), read.truncated),
        (bytes, MAX_SHOWN_BYTES, true)
    );
}

#[tokio::test]
async fn workspace_read_refuses_each_wrong_param_at_its_pointer() {
    let (_daemon, mut client) = started().await;
    let general = listed(&mut client, None).await;
    put(&general.folder, "notes.txt", b"kept");
    let cases = [
        (file(None, "missing.txt"), at(ErrorCode::WORKSPACE_FILE_NOT_FOUND, "/path")),
        (file(None, "../state.db"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(None, "/etc/hosts"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(None, "C:/Windows/win.ini"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(None, "NUL"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(Some("Poet"), "notes.txt"), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook")),
    ];
    for (params, expected) in cases {
        let path = params.path.clone();
        assert_eq!(refusal(client.read_workspace_file(&params).await), expected, "{path}");
    }
}

#[tokio::test]
async fn workspace_delete_removes_the_file_and_the_folders_it_empties() {
    let (_daemon, mut client) = started().await;
    let general = listed(&mut client, None).await;
    put(&general.folder, "out/q3/report.txt", b"done");
    put(&general.folder, "keep.txt", b"kept");
    client.delete_workspace_file(&file(None, "OUT/q3/report.txt")).await.unwrap();
    assert_eq!(paths(&mut client, None).await, ["keep.txt"]);
    assert!(!Path::new(&general.folder).join("out").exists());
}

#[tokio::test]
async fn workspace_delete_refuses_each_wrong_param_at_its_pointer_and_deletes_nothing() {
    let (_daemon, mut client) = started().await;
    let general = listed(&mut client, None).await;
    put(&general.folder, "keep.txt", b"kept");
    let cases = [
        (file(None, "missing.txt"), at(ErrorCode::WORKSPACE_FILE_NOT_FOUND, "/path")),
        (file(None, "../keep.txt"), at(ErrorCode::INVALID_PARAMS, "/path")),
        (file(Some("Poet"), "keep.txt"), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook")),
    ];
    for (params, expected) in cases {
        assert_eq!(refusal(client.delete_workspace_file(&params).await), expected);
    }
    assert_eq!(paths(&mut client, None).await, ["keep.txt"]);
}

#[tokio::test]
async fn workspace_clear_empties_one_workspace_and_leaves_the_others() {
    let (_daemon, mut client) = started().await;
    let general = listed(&mut client, None).await;
    let analyst = listed(&mut client, Some("Analyst")).await;
    put(&general.folder, "a/b.txt", b"general");
    put(&analyst.folder, "c.txt", b"analyst");
    client.clear_workspace(&of(None)).await.unwrap();
    assert_eq!(paths(&mut client, None).await, Vec::<String>::new());
    assert_eq!(paths(&mut client, Some("Analyst")).await, ["c.txt"]);
    let unknown = client.clear_workspace(&of(Some("Poet"))).await;
    assert_eq!(refusal(unknown), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook"));
}

#[tokio::test]
async fn workspace_of_a_removed_playbook_leaves_the_list_and_its_folder_is_deleted() {
    let (_daemon, mut client) = started().await;
    let analyst = listed(&mut client, Some("Analyst")).await;
    put(&analyst.folder, "notes.txt", b"hello");
    client.remove_playbook("Analyst").await.unwrap();
    let workspaces = client.workspaces().await.unwrap().workspaces;
    assert!(workspaces.iter().all(|w| w.playbook.as_deref() != Some("Analyst")));
    assert!(!Path::new(&analyst.folder).exists());
}

#[tokio::test]
async fn workspace_of_a_renamed_playbook_keeps_its_files() {
    let (_daemon, mut client) = started().await;
    let analyst = listed(&mut client, Some("Analyst")).await;
    put(&analyst.folder, "notes.txt", b"hello");
    let mut renaming = playbook("Auditor", &[]);
    renaming.replaces = Some("Analyst".into());
    client.save_playbook(&renaming).await.unwrap();
    assert_eq!(listed(&mut client, Some("Auditor")).await.folder, analyst.folder);
    assert_eq!(paths(&mut client, Some("Auditor")).await, ["notes.txt"]);
}

fn ask(playbook: Option<&str>) -> CompleteParams {
    let message = ChatMessage { role: Role::User, content: "Count the rows.".into(), echo: None };
    CompleteParams {
        model: None,
        messages: vec![message],
        playbook: playbook.map(str::to_owned),
        conversation: None,
    }
}

/// What a tool result sent back to the model says, as JSON.
fn parsed(result: &str) -> Value {
    serde_json::from_str(result).unwrap()
}

#[tokio::test]
async fn session_complete_code_run_writes_in_the_playbooks_workspace_and_returns_what_it_printed() {
    let code = "open('rows.txt', 'w').write('a\\nb\\n')\nprint(len(open('rows.txt').readlines()))";
    let calls = vec![
        call("workspace_write", json!({ "path": "input.txt", "text": "x" })),
        call("code_run", json!({ "code": code })),
    ];
    let reply = Reply::calls_then_answers(calls, "Two rows.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let tools = ["workspace.write", "code.run"];
    client.save_playbook(&playbook("Analyst", &tools)).await.unwrap();
    let answered = client.complete(&ask(Some("Analyst")), |_| {}, pending()).await.unwrap();
    assert_eq!(answered.text, "Two rows.");
    let sent = results_sent(fake.completions().last().unwrap());
    let ran = parsed(sent.last().unwrap());
    assert_eq!(
        (&ran["ending"], &ran["exit_code"], &ran["stdout"]),
        (&json!("exited"), &json!(0), &json!("2\n"))
    );
    assert_eq!(paths(&mut client, Some("Analyst")).await, ["input.txt", "rows.txt"]);
    assert_eq!(paths(&mut client, None).await, Vec::<String>::new());
}
