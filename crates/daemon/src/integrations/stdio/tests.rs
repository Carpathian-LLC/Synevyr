use std::path::PathBuf;

use serde_json::json;
use synevyr_testkit::{
    CRASH_CODE, CRASH_LINE, LISTING_FAILS, ScriptedPeer, fake_server_command,
    serve_fake_mcp_if_asked,
};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::integrations::fixtures::{naming, uncancelled_call, uncancelled_list};
use crate::integrations::{Content, Limits, MAX_MESSAGE, McpClient, McpServer};

/// The test a copy of this binary runs to become the fake server.
const ENTRY: &str = "integrations::stdio::tests::fake_server_without_scenario_returns";

/// The entry point of the fake server. In a normal run it returns at once and passes.
#[test]
fn fake_server_without_scenario_returns() {
    serve_fake_mcp_if_asked();
}

/// The fake server as a local server, with `env` in place of the variable that makes it serve.
fn fake_server(env: Option<Vec<(String, String)>>) -> McpServer {
    let command = fake_server_command(ENTRY).unwrap();
    McpServer::Local {
        program: command.program,
        args: command.args,
        env: env.unwrap_or(command.env),
        working_dir: None,
    }
}

async fn connected() -> McpClient {
    McpClient::connect(&fake_server(None), Limits::default()).await.unwrap()
}

fn text(content: &[Content]) -> String {
    content.iter().map(ToString::to_string).collect()
}

#[tokio::test]
async fn spawn_relative_program_is_refused() {
    let launch =
        Launch { program: Path::new("bin/server"), args: &[], env: &[], working_dir: None };

    let refused = spawn(&launch, &naming(&[]), MAX_MESSAGE).err().unwrap();

    assert_eq!(refused, McpError::NotAbsolute { program: PathBuf::from("bin/server") });
}

#[tokio::test]
async fn spawn_missing_program_is_program_not_found() {
    let program = std::env::current_exe().unwrap().with_file_name("no-such-mcp-server");
    let launch = Launch { program: &program, args: &[], env: &[], working_dir: None };

    let refused = spawn(&launch, &naming(&[]), MAX_MESSAGE).err().unwrap();

    assert_eq!(refused, McpError::ProgramNotFound { program });
}

#[tokio::test]
async fn connect_fake_server_agrees_on_its_version_past_output_that_isnt_json() {
    let client = connected().await;

    let info = client.server();
    assert_eq!(info.name, "fake-mcp");
    assert_eq!(info.version, "1.0.0");
    assert_eq!(info.protocol_version, "2025-06-18");
    assert_eq!(info.capabilities, json!({ "tools": {} }));
    client.close().await.unwrap();
}

#[tokio::test]
async fn call_tool_echo_returns_its_text() {
    let client = connected().await;
    let never = CancellationToken::new();

    let tools = uncancelled_list(&client).await.unwrap();
    let echoed = client.call_tool("echo", json!({ "text": "hello" }), &never).await.unwrap();

    let names: Vec<_> = tools.iter().map(|tool| tool.name.as_str()).collect();
    assert_eq!(names, ["echo", "crash", "spawn"]);
    assert_eq!(echoed.content, vec![Content::Text("hello".to_owned())]);
    assert!(!echoed.is_error);
    client.close().await.unwrap();
}

/// The value of `variable` in the environment of a server started with `env`.
async fn variable_in(env: Option<Vec<(String, String)>>, variable: &str) -> String {
    let client = McpClient::connect(&fake_server(env), Limits::default()).await.unwrap();
    let never = CancellationToken::new();
    let echoed = client.call_tool("echo", json!({ "variable": variable }), &never).await.unwrap();
    client.close().await.unwrap();
    text(&echoed.content)
}

#[tokio::test]
async fn spawn_puts_the_programs_folder_first_on_the_path_it_inherits() {
    let folder = std::env::current_exe().unwrap().parent().unwrap().to_owned();

    let path = variable_in(None, "PATH").await;

    let folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    assert_eq!(folders.first(), Some(&folder), "{path}");
    let inherited: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    assert_eq!(folders.get(1..), Some(inherited.as_slice()), "{path}");
}

#[tokio::test]
async fn spawn_keeps_a_path_the_servers_variables_set() {
    let mut env = fake_server_command(ENTRY).unwrap().env;
    let given = std::env::temp_dir().to_string_lossy().into_owned();
    env.push(("PATH".to_owned(), given.clone()));

    assert_eq!(variable_in(Some(env), "PATH").await, given);
}

#[test]
fn program_first_with_no_inherited_path_is_the_programs_folder_alone() {
    let folder = std::env::temp_dir().join("tools");
    let path = program_first(&folder.join("npx"), None, &[]).unwrap();
    assert_eq!(std::env::split_paths(&path).collect::<Vec<_>>(), [folder]);
}

#[cfg(windows)]
#[test]
fn program_first_leaves_a_path_the_variables_set_in_any_case() {
    let env = [("Path".to_owned(), "C:\\tools".to_owned())];
    assert_eq!(program_first(Path::new("C:\\node\\npx.cmd"), None, &env), None);
}

#[tokio::test]
async fn call_tool_server_crashing_mid_call_returns_its_code_and_stderr() {
    let client = connected().await;

    let crashed = uncancelled_call(&client, "crash", json!({})).await.unwrap_err();

    let McpError::Exited { status, stderr, .. } = &crashed else {
        panic!("expected Exited, got {crashed:?}");
    };
    assert!(status.contains(&CRASH_CODE.to_string()), "{status}");
    assert_eq!(stderr.last().map(String::as_str), Some(CRASH_LINE));
    assert!(crashed.to_string().contains(CRASH_LINE), "{crashed}");
    let after = uncancelled_list(&client).await.unwrap_err();
    assert_eq!(after, crashed);
}

#[tokio::test]
async fn list_tools_server_repeating_a_variable_as_it_exits_blanks_it_from_its_stderr() {
    let token = "token-6a0f2e91";
    let mut env = fake_server_command(ENTRY).unwrap().env;
    env.push((LISTING_FAILS.to_owned(), "TOKEN".to_owned()));
    env.push(("TOKEN".to_owned(), token.to_owned()));
    let client = McpClient::connect(&fake_server(Some(env)), Limits::default()).await.unwrap();

    let refused = uncancelled_list(&client).await.unwrap_err();

    let McpError::Exited { stderr, .. } = &refused else {
        panic!("expected Exited, got {refused:?}");
    };
    let last = stderr.last().map(String::as_str);
    assert_eq!(last, Some("fake-mcp: the token [TOKEN] was refused"), "{refused:?}");
    assert!(!format!("{refused} {refused:?}").contains(token), "{refused:?}");
}

#[tokio::test]
async fn connect_server_that_exits_at_once_returns_exited() {
    let refused =
        McpClient::connect(&fake_server(Some(Vec::new())), Limits::default()).await.err().unwrap();

    assert!(matches!(refused, McpError::Exited { .. }), "{refused:?}");
}

/// The process the `spawn` tool starts shares the server's stderr, so the pipe closes only once
/// that process is gone. A close that returns `Ok` waited for exactly that.
#[tokio::test]
async fn close_server_with_a_child_process_leaves_none_running() {
    let client = connected().await;
    let started = uncancelled_call(&client, "spawn", json!({})).await.unwrap();
    assert!(text(&started.content).starts_with("started "), "{started:?}");

    let closed = client.close().await;

    assert_eq!(closed, Ok(()));
}

/// The output can end before the exit is seen. Here it always does: the output is a pipe the
/// test closes, while the server waits on its input and runs until it's killed.
#[tokio::test(start_paused = true)]
async fn supervise_output_ending_before_the_exit_reports_the_exit() {
    let fake = fake_server_command(ENTRY).unwrap();
    let launch =
        Launch { program: &fake.program, args: &fake.args, env: &fake.env, working_dir: None };
    let tree = Tree::new(command(&launch).spawn().unwrap());
    let (server, client) = ScriptedPeer::connect();
    let (read, write) = tokio::io::split(client);
    let stop = CancellationToken::new();
    let (peer, ending) = peer::start(read, write, naming(&[]), MAX_MESSAGE, stop.clone());
    let (stderr, tail, label) = (tokio::spawn(async {}), Tail::default(), "server".to_owned());
    drop(server);

    let supervised = supervise(Supervised { tree, ending, stop, stderr, tail, label }).await;

    assert_eq!(supervised, Ok(()));
    let ended = peer.request("tools/list", json!({}), false).await.unwrap_err();
    assert!(matches!(ended, McpError::Exited { .. }), "{ended:?}");
}

#[tokio::test]
async fn drain_stderr_long_line_keeps_reading_past_it() {
    let long = "x".repeat(MAX_STDERR_LINE * 3);
    let input = format!("{long}\nfirst\r\n\n  \nsecond");
    let tail = Tail::default();

    drain_stderr(input.as_bytes(), naming(&[]), Arc::clone(&tail)).await;

    let kept: Vec<String> = lock(&tail).iter().cloned().collect();
    assert_eq!(kept, ["x".repeat(MAX_STDERR_LINE), "first".to_owned(), "second".to_owned()]);
}

#[tokio::test]
async fn drain_stderr_line_cut_through_a_secret_keeps_none_of_it() {
    let token = "token-6a0f2e91";
    let before = "x".repeat(MAX_STDERR_LINE - 5);
    let input = format!("{before}{token} was refused\nthe token {token} again");
    let tail = Tail::default();

    drain_stderr(input.as_bytes(), naming(&[("TOKEN", token)]), Arc::clone(&tail)).await;

    let kept: Vec<String> = lock(&tail).iter().cloned().collect();
    assert_eq!(kept, [before, "the token [TOKEN] again".to_owned()]);
}

#[tokio::test]
async fn drain_stderr_line_cut_inside_a_character_of_a_secret_keeps_none_of_it() {
    let token = "t\u{f6}ken-6a0f2e91";
    let before = "x".repeat(MAX_STDERR_LINE - 2);
    let input = format!("{before}{token}");
    let tail = Tail::default();

    drain_stderr(input.as_bytes(), naming(&[("TOKEN", token)]), Arc::clone(&tail)).await;

    let kept: Vec<String> = lock(&tail).iter().cloned().collect();
    assert_eq!(kept, [before]);
}

#[tokio::test]
async fn drain_stderr_many_lines_keeps_the_last_ones() {
    let lines: Vec<String> = (0..STDERR_TAIL + 5).map(|n| format!("line {n}")).collect();
    let input = lines.join("\n");
    let tail = Tail::default();

    drain_stderr(input.as_bytes(), naming(&[]), Arc::clone(&tail)).await;

    let kept = lock(&tail);
    assert_eq!(kept.len(), STDERR_TAIL);
    assert_eq!(kept.front().map(String::as_str), Some("line 5"));
}
