//! Conformance: `integration.list`, `integration.add`, `integration.refresh` and
//! `integration.remove`, and an integration's tools as a model calls them through the tool
//! loop. Every server is a testkit fake on this machine.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::collections::BTreeMap;
use std::future::pending;

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_daemon::SecretStore;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AddIntegrationParams, CallStatus, ChatMessage, CompleteParams, CompleteResult, Grade,
    IntegrationInfo, IntegrationKind, IntegrationStage, PlaybookSpec, Role, SavePlaybookParams,
    ServerSpec, ToolCallInfo,
};
use synevyr_testkit::{
    CRASH_LINE, EXTRA_TOOLS, FakeMcpHttp, HttpEra, LISTING_FAILS, Reply, TestDaemon, call,
    connected_daemon, conversed, fake_server_command, refusal, refusal_with_message, results_sent,
    serve_fake_mcp_if_asked,
};

/// The test a copy of this binary runs to become the fake server.
const ENTRY: &str = "fake_server_entry_without_scenario_returns";

/// An environment value distinctive enough that finding it anywhere means it leaked.
const TOKEN: &str = "token-7d41c9aa";
/// A key, likewise.
const KEY: &str = "key-0b5e93c4f1";
/// A token in a remote server's address, likewise.
const ROUTE: &str = "route-5c2e8a71";
/// What the fake server's crash line says after its program name, kept as a secret too.
const CRASH_NOTE: &str = "out of disk space";
/// Far longer than a cancellation takes to reach a server, and far shorter than the read
/// timeout that would end a call nobody cancelled.
const HANG_UP_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The entry point of the fake server. In a normal run it returns at once and passes.
#[test]
fn fake_server_entry_without_scenario_returns() {
    serve_fake_mcp_if_asked();
}

/// The fake server as `integration.add` takes it, with `TOKEN` and `DISK_NOTE` secret, and
/// `extra` set too.
fn stdio(extra: &[(&str, &str)]) -> ServerSpec {
    let fake = fake_server_command(ENTRY).unwrap();
    let mut env: BTreeMap<String, String> = fake.env.into_iter().collect();
    env.insert("TOKEN".into(), TOKEN.into());
    env.insert("DISK_NOTE".into(), CRASH_NOTE.into());
    env.extend(extra.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
    let command = fake.program.to_string_lossy().into_owned();
    ServerSpec::Stdio { command, args: fake.args, env }
}

/// `fake`'s address with [`ROUTE`] in its path, and `key`.
fn http(fake: &FakeMcpHttp, key: Option<&str>) -> ServerSpec {
    let url = fake.url().replace("/mcp", &format!("/s/{ROUTE}/mcp"));
    ServerSpec::Http { url, key: key.map(str::to_owned) }
}

fn named(name: &str, server: ServerSpec) -> AddIntegrationParams {
    AddIntegrationParams { name: name.to_owned(), server }
}

async fn add(
    client: &mut Client,
    params: &AddIntegrationParams,
) -> Result<IntegrationInfo, ClientError> {
    client.add_integration(params, |_| {}, pending()).await
}

fn tool_names(info: &IntegrationInfo) -> Vec<&str> {
    let mut names: Vec<&str> = info.tools.iter().map(|tool| tool.name.as_str()).collect();
    names.sort_unstable();
    names
}

/// The names of every integration the daemon lists.
async fn listed(client: &mut Client) -> Vec<String> {
    let integrations = client.integrations().await.unwrap().integrations;
    integrations.into_iter().map(|info| info.name).collect()
}

/// Every byte the daemon keeps in its state files, as text.
fn state_text(daemon: &TestDaemon) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(daemon.home().root()).unwrap() {
        let path = entry.unwrap().path();
        let is_state = path.file_name().unwrap().to_string_lossy().starts_with("state");
        if is_state && path.is_file() {
            text.push_str(&String::from_utf8_lossy(&std::fs::read(&path).unwrap()));
        }
    }
    text
}

/// Asks, approving every call that waits, and returns the answer and each call every time it
/// changed, in order.
async fn approved(client: &mut Client) -> (Result<CompleteResult, ClientError>, Vec<ToolCallInfo>) {
    approved_until(client, pending()).await
}

/// [`approved`], cancelling the ask once `cancel` ends.
async fn approved_until(
    client: &mut Client,
    cancel: impl Future<Output = ()>,
) -> (Result<CompleteResult, ClientError>, Vec<ToolCallInfo>) {
    let ask = CompleteParams {
        model: None,
        messages: vec![ChatMessage {
            role: Role::User,
            content: "Check the docs.".into(),
            echo: None,
        }],
        playbook: None,
    };
    conversed(client, &ask, true, cancel).await
}

#[tokio::test]
async fn integration_add_of_a_local_server_lists_its_tools_at_g3_and_reports_each_stage() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut stages = Vec::new();
    let params = named("docs", stdio(&[]));
    let info = client.add_integration(&params, |stage| stages.push(stage), pending()).await;
    let info = info.unwrap();
    assert_eq!(stages, [IntegrationStage::Connecting, IntegrationStage::Listing]);
    let program = fake_server_command(ENTRY).unwrap().program;
    let file_name = program.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!((info.kind, info.display.as_str()), (IntegrationKind::Stdio, file_name.as_str()));
    assert_eq!(tool_names(&info), ["docs.crash", "docs.echo", "docs.spawn"]);
    let at = (Grade::G3, Grade::G1, Some("docs"));
    let graded =
        info.tools.iter().all(|tool| (tool.grade, tool.floor, tool.integration.as_deref()) == at);
    assert!(graded, "{:?}", info.tools);
    assert_eq!(info.last_error, None);
    let tools = client.tools().await.unwrap().tools;
    let marked: Vec<(&str, Option<&str>)> =
        tools.iter().map(|tool| (tool.name.as_str(), tool.integration.as_deref())).collect();
    assert!(marked.contains(&("docs.echo", Some("docs"))), "{marked:?}");
    assert!(marked.contains(&("time.now", None)), "{marked:?}");
}

#[tokio::test]
async fn integration_add_of_a_remote_server_sends_its_key_and_lists_and_stores_only_its_host() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let info = add(&mut client, &named("web", http(&fake, Some(KEY)))).await.unwrap();
    assert_eq!((info.kind, info.display.as_str()), (IntegrationKind::Http, "127.0.0.1"));
    assert_eq!(tool_names(&info), ["web.ask"]);
    let bearer = format!("Bearer {KEY}");
    let sent =
        fake.visits().iter().all(|visit| visit.headers.get("authorization") == Some(&bearer));
    assert!(sent, "a request went without the key");
    let list = serde_json::to_string(&client.integrations().await.unwrap()).unwrap();
    assert!(!list.contains(KEY) && !list.contains(ROUTE), "{list}");
    let state = state_text(&daemon);
    assert!(!state.contains(KEY) && !state.contains(ROUTE), "a secret is in the state file");
    let url = daemon.secrets().get("integration/web/url").unwrap().unwrap();
    assert!(url.expose().contains(ROUTE));
    assert_eq!(daemon.secrets().get("integration/web/key").unwrap().unwrap().expose(), KEY);
}

#[tokio::test]
async fn integration_add_keeps_env_values_in_the_keychain_and_never_in_a_list_or_the_state() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    let list = serde_json::to_string(&client.integrations().await.unwrap()).unwrap();
    assert!(!list.contains(TOKEN), "{list}");
    assert!(!state_text(&daemon).contains(TOKEN), "the env value is in the state file");
    let kept = daemon.secrets().get("integration/docs/env/TOKEN").unwrap().unwrap();
    assert_eq!(kept.expose(), TOKEN);
}

#[tokio::test]
async fn integration_add_with_a_name_that_isnt_valid_is_refused_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let (code, field) = refusal(add(&mut client, &named("Docs!", stdio(&[]))).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::INVALID_PARAMS, Some("/name")));
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
}

#[tokio::test]
async fn integration_add_of_a_name_already_connected_is_refused_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let params = named("docs", stdio(&[]));
    add(&mut client, &params).await.unwrap();
    let mut stages = Vec::new();
    let again = client.add_integration(&params, |stage| stages.push(stage), pending()).await;
    let (code, field) = refusal(again);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_EXISTS, Some("/name")));
    assert_eq!(stages, [], "the server was started for a name already taken");
}

#[tokio::test]
async fn integration_add_of_a_server_param_it_cant_use_is_refused_at_that_param() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut bad_env = BTreeMap::new();
    bad_env.insert("FILES-TOKEN".to_owned(), TOKEN.to_owned());
    let program = fake_server_command(ENTRY).unwrap().program.to_string_lossy().into_owned();
    let cases = [
        (
            ServerSpec::Stdio {
                command: "files-server".into(),
                args: vec![],
                env: BTreeMap::new(),
            },
            "/server/command",
        ),
        (
            ServerSpec::Stdio { command: program, args: vec![], env: bad_env },
            "/server/env/FILES-TOKEN",
        ),
        (
            ServerSpec::Http { url: format!("ftp://mcp.example.com/{ROUTE}"), key: None },
            "/server/url",
        ),
        (
            ServerSpec::Http { url: "http://mcp.example.com/mcp".into(), key: Some(KEY.into()) },
            "/server/url",
        ),
    ];
    for (server, pointer) in cases {
        let (code, field, message) =
            refusal_with_message(add(&mut client, &named("docs", server)).await);
        assert_eq!(
            (code, field.as_deref()),
            (ErrorCode::INVALID_PARAMS, Some(pointer)),
            "{message}"
        );
        let shown = [TOKEN, KEY, ROUTE].iter().any(|secret| message.contains(secret));
        assert!(!shown, "{message}");
    }
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
}

#[tokio::test]
async fn integration_add_of_a_program_that_does_not_exist_fails_at_the_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let command =
        std::env::temp_dir().join("synevyr-no-such-server").to_string_lossy().into_owned();
    let server = ServerSpec::Stdio { command, args: vec![], env: BTreeMap::new() };
    let (code, field) = refusal(add(&mut client, &named("docs", server)).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_FAILED, Some("/server/command")));
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
}

#[tokio::test]
async fn integration_add_of_a_local_server_that_stops_repeating_its_token_blanks_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let server = stdio(&[(LISTING_FAILS, "TOKEN")]);
    let (code, field, message) =
        refusal_with_message(add(&mut client, &named("docs", server)).await);
    assert_eq!((code, field), (ErrorCode::INTEGRATION_FAILED, None), "{message}");
    assert!(message.contains("the token [TOKEN] was refused"), "{message}");
    assert!(!message.contains(TOKEN), "{message}");
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
}

/// The token runs past the length an error keeps of a server's words, so a cut made before
/// the blanking would leave its start.
#[tokio::test]
async fn integration_add_of_a_local_server_that_stops_repeating_a_long_token_blanks_all_of_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let long = format!("long-{}", "5d".repeat(200));
    let server = stdio(&[(LISTING_FAILS, "LONG"), ("LONG", long.as_str())]);
    let (code, _, message) = refusal_with_message(add(&mut client, &named("docs", server)).await);
    assert_eq!(code, ErrorCode::INTEGRATION_FAILED, "{message}");
    assert!(message.contains("the token [LONG] was refused"), "{message}");
    assert!(!message.contains("long-5d5d"), "{message}");
}

/// The server repeats its address, whose path holds a token that runs past the length an
/// error keeps of a server's words.
#[tokio::test]
async fn integration_add_of_a_server_repeating_a_long_address_blanks_all_of_its_path() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Refusing(500)).await.unwrap();
    let route = format!("route-{}", "8e".repeat(200));
    let url = fake.url().replace("/mcp", &format!("/s/{route}/mcp"));
    let server = ServerSpec::Http { url, key: None };
    let (code, _, message) = refusal_with_message(add(&mut client, &named("web", server)).await);
    assert_eq!(code, ErrorCode::INTEGRATION_FAILED, "{message}");
    assert!(message.contains("refused [URL path]: no key"), "{message}");
    assert!(!message.contains("route-8e8e"), "{message}");
}

#[tokio::test]
async fn integration_add_of_a_server_that_refuses_the_key_fails_at_the_key_without_showing_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Refusing(401)).await.unwrap();
    let (code, field, message) =
        refusal_with_message(add(&mut client, &named("web", http(&fake, Some(KEY)))).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_FAILED, Some("/server/key")));
    assert!(!message.contains(KEY) && !message.contains(ROUTE), "{message}");
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
    assert!(daemon.secrets().get("integration/web/key").unwrap().is_none());
}

#[tokio::test]
async fn integration_add_of_a_server_that_answers_with_an_error_status_fails_at_the_url() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Refusing(500)).await.unwrap();
    let (code, field, message) =
        refusal_with_message(add(&mut client, &named("web", http(&fake, None))).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_FAILED, Some("/server/url")));
    assert!(!message.contains(ROUTE), "{message}");
}

#[tokio::test]
async fn integration_add_of_a_server_that_shares_no_version_fails_with_no_param() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Outdated).await.unwrap();
    let (code, field) = refusal(add(&mut client, &named("web", http(&fake, None))).await);
    assert_eq!((code, field), (ErrorCode::INTEGRATION_FAILED, None));
}

#[tokio::test]
async fn integration_add_of_a_tool_named_as_a_built_in_is_refused_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let server = stdio(&[(EXTRA_TOOLS, "fetch")]);
    let (code, field, message) =
        refusal_with_message(add(&mut client, &named("web", server)).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::TOOL_NAME_CONFLICT, Some("/name")));
    assert!(message.contains("web.fetch"), "{message}");
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
}

#[tokio::test]
async fn integration_add_of_two_tools_a_model_would_call_alike_is_refused_with_no_param() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let server = stdio(&[(EXTRA_TOOLS, "read/file,read_file")]);
    let (code, field, message) =
        refusal_with_message(add(&mut client, &named("docs", server)).await);
    assert_eq!((code, field), (ErrorCode::TOOL_NAME_CONFLICT, None));
    assert!(message.contains("docs_read_file"), "{message}");
}

#[tokio::test]
async fn integration_add_cancelled_while_its_tools_are_listed_keeps_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    fake.hold_tool_listings();
    let params = named("web", http(&fake, Some(KEY)));
    let cancelled = client.add_integration(&params, |_| {}, fake.listing_held()).await;
    assert_eq!(refusal(cancelled).0, ErrorCode::CANCELLED);
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
    assert!(daemon.secrets().get("integration/web/key").unwrap().is_none());
}

#[tokio::test]
async fn integration_refresh_of_a_server_that_stopped_fails_keeps_its_tools_and_records_why() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let added = add(&mut client, &named("web", http(&fake, None))).await.unwrap();
    drop(fake);
    let failed = client.refresh_integration("web", |_| {}, pending()).await;
    let (code, field, message) = refusal_with_message(failed);
    assert_eq!((code, field), (ErrorCode::INTEGRATION_FAILED, None));
    assert!(!message.contains(ROUTE), "{message}");
    let kept = client.integrations().await.unwrap().integrations;
    let kept = kept.first().unwrap();
    assert_eq!(tool_names(kept), tool_names(&added));
    assert_eq!(kept.last_error.as_deref(), Some(message.as_str()));
}

#[tokio::test]
async fn integration_refresh_after_its_server_crashed_connects_again_and_clears_the_last_error() {
    let reply = Reply::calls_then_answers(vec![call("docs_crash", json!({}))], "Done.");
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], reply).await;
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    approved(&mut client).await.0.unwrap();
    let crashed = client.integrations().await.unwrap().integrations;
    assert!(crashed.first().unwrap().last_error.is_some(), "the crash left no last error");
    let mut stages = Vec::new();
    let refreshed = client.refresh_integration("docs", |stage| stages.push(stage), pending()).await;
    let refreshed = refreshed.unwrap();
    assert_eq!(stages, [IntegrationStage::Connecting, IntegrationStage::Listing]);
    assert_eq!(tool_names(&refreshed), ["docs.crash", "docs.echo", "docs.spawn"]);
    assert_eq!(refreshed.last_error, None);
}

#[tokio::test]
async fn integration_refresh_cancelled_while_its_tools_are_listed_keeps_the_tools_it_had() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let added = add(&mut client, &named("web", http(&fake, None))).await.unwrap();
    fake.hold_tool_listings();
    let cancelled = client.refresh_integration("web", |_| {}, fake.listing_held()).await;
    assert_eq!(refusal(cancelled).0, ErrorCode::CANCELLED);
    let kept = client.integrations().await.unwrap().integrations;
    let kept = kept.first().unwrap();
    assert_eq!(tool_names(kept), tool_names(&added));
    assert_eq!(kept.last_error, None);
}

/// A remove from another client while a refresh waits on the server's tools.
#[tokio::test]
async fn integration_refresh_of_one_removed_meanwhile_is_refused_and_puts_no_tool_back() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, mut other) = (daemon.client().await.unwrap(), daemon.client().await.unwrap());
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    add(&mut client, &named("web", http(&fake, None))).await.unwrap();
    fake.hold_tool_listings();
    let removed = async {
        fake.listing_held().await;
        other.remove_integration("web").await.unwrap();
        fake.release_tool_listings();
    };
    let refreshing = client.refresh_integration("web", |_| {}, pending());
    let (refreshed, ()) = tokio::join!(refreshing, removed);
    let (code, field, message) = refusal_with_message(refreshed);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_NOT_FOUND, Some("/name")));
    assert!(message.contains("was removed during the refresh"), "{message}");
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
    let tools = client.tools().await.unwrap().tools;
    assert!(tools.iter().all(|tool| tool.integration.is_none()), "{tools:?}");
}

/// A remove, then an add under the same name, while a refresh waits on the old server.
#[tokio::test]
async fn integration_refresh_of_one_removed_and_added_again_meanwhile_leaves_the_new_one_alone() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, mut other) = (daemon.client().await.unwrap(), daemon.client().await.unwrap());
    let fake = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    add(&mut client, &named("web", http(&fake, None))).await.unwrap();
    fake.hold_tool_listings();
    let replaced = async {
        fake.listing_held().await;
        other.remove_integration("web").await.unwrap();
        let again = add(&mut other, &named("web", stdio(&[]))).await.unwrap();
        fake.release_tool_listings();
        again
    };
    let refreshing = client.refresh_integration("web", |_| {}, pending());
    let (refreshed, again) = tokio::join!(refreshing, replaced);
    let (code, field, message) = refusal_with_message(refreshed);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_NOT_FOUND, Some("/name")));
    assert!(message.contains("was removed during the refresh"), "{message}");
    let kept = client.integrations().await.unwrap().integrations;
    let kept = kept.first().unwrap();
    assert_eq!(tool_names(kept), tool_names(&again));
    assert_eq!(kept.last_error, None);
}

#[tokio::test]
async fn integration_refresh_or_remove_of_a_name_not_connected_is_refused_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let refreshed = client.refresh_integration("docs", |_| {}, pending()).await;
    let (code, field) = refusal(refreshed);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_NOT_FOUND, Some("/name")));
    let (code, field) = refusal(client.remove_integration("docs").await);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_NOT_FOUND, Some("/name")));
}

#[tokio::test]
async fn integration_remove_takes_its_tools_away_and_deletes_its_secrets_and_grades() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let params = named("docs", stdio(&[]));
    add(&mut client, &params).await.unwrap();
    client.grade_tool("docs.echo", Grade::G1).await.unwrap();
    client.remove_integration("docs").await.unwrap();
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
    let tools = client.tools().await.unwrap().tools;
    assert!(tools.iter().all(|tool| tool.integration.is_none()), "{tools:?}");
    assert!(daemon.secrets().get("integration/docs/env/TOKEN").unwrap().is_none());
    let again = add(&mut client, &params).await.unwrap();
    let echo = again.tools.iter().find(|tool| tool.name == "docs.echo").unwrap();
    assert_eq!(echo.grade, Grade::G3);
}

#[tokio::test]
async fn integration_remove_while_a_playbook_offers_its_tool_is_refused_naming_the_playbook() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    let playbook = PlaybookSpec {
        name: "Analyst".into(),
        description: String::new(),
        instructions: "Check the docs.".into(),
        skills: vec![],
        tools: vec!["time.now".into(), "docs.echo".into()],
        preauthorized: vec![],
        model: None,
    };
    let mut save = SavePlaybookParams { playbook, replaces: None };
    client.save_playbook(&save).await.unwrap();
    let (code, field, message) = refusal_with_message(client.remove_integration("docs").await);
    assert_eq!((code, field.as_deref()), (ErrorCode::INTEGRATION_IN_USE, Some("/name")));
    assert!(message.contains("offered by Analyst."), "{message}");
    assert_eq!(listed(&mut client).await, ["docs"]);
    assert!(daemon.secrets().get("integration/docs/env/TOKEN").unwrap().is_some());
    save.playbook.tools.retain(|tool| tool != "docs.echo");
    save.replaces = Some("Analyst".into());
    client.save_playbook(&save).await.unwrap();
    client.remove_integration("docs").await.unwrap();
    assert_eq!(listed(&mut client).await, Vec::<String>::new());
}

#[tokio::test]
async fn tool_grade_of_an_integration_tool_goes_down_to_g1_and_no_lower() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    assert_eq!(client.grade_tool("docs.echo", Grade::G1).await.unwrap().grade, Grade::G1);
    let (code, field, message) =
        refusal_with_message(client.grade_tool("docs.echo", Grade::G0).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::GRADE_BELOW_FLOOR, Some("/grade")));
    assert!(message.contains("comes from an integration, so it can't run below G1"), "{message}");
}

#[tokio::test]
async fn session_complete_integration_tool_waits_at_g3_runs_once_approved_and_returns_its_result() {
    let calls = vec![call("docs_echo", json!({ "text": "Kyiv" }))];
    let reply = Reply::calls_then_answers(calls, "Done.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    let (answer, seen) = approved(&mut client).await;
    assert_eq!(answer.unwrap().text, "Done.");
    let statuses: Vec<CallStatus> = seen.iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Waiting, CallStatus::Running, CallStatus::Done]);
    let first = seen.first().unwrap();
    assert_eq!((first.tool.as_str(), first.grade), ("docs.echo", Grade::G3));
    assert_eq!(results_sent(fake.completions().last().unwrap()), ["Kyiv"]);
}

#[tokio::test]
async fn session_complete_cancelled_while_an_integration_tool_runs_stops_it_on_its_server() {
    let calls = vec![call("web_region", json!({ "region": "north" }))];
    let reply = Reply::calls_then_answers(calls, "Done.");
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let server = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    add(&mut client, &named("web", http(&server, None))).await.unwrap();
    server.hold_tool_calls();
    let (answer, seen) = approved_until(&mut client, server.call_held()).await;
    assert_eq!(refusal(answer).0, ErrorCode::CANCELLED);
    let statuses: Vec<CallStatus> = seen.iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Waiting, CallStatus::Running, CallStatus::Stopped]);
    let dropped = tokio::time::timeout(HANG_UP_LIMIT, server.call_dropped()).await;
    assert!(dropped.is_ok(), "the server's call went on after the chat was cancelled");
    assert_eq!(fake.completions().len(), 1, "the model was asked again after the cancel");
    drop(client);
    let log = daemon.model_log().await.unwrap();
    let lines: Vec<Value> = log.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let [line] = lines.as_slice() else { panic!("{lines:?}") };
    let logged: Vec<ToolCallInfo> = serde_json::from_value(line["calls"].clone()).unwrap();
    let logged: Vec<CallStatus> = logged.iter().map(|call| call.status).collect();
    assert_eq!(logged, [CallStatus::Stopped], "{line}");
}

#[tokio::test]
async fn session_complete_integration_tool_after_a_crash_connects_again_and_blanks_secrets() {
    let calls =
        vec![call("docs_crash", json!({})), call("docs_echo", json!({ "variable": "TOKEN" }))];
    let reply = Reply::calls_then_answers(calls, "Done.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    let (answer, _) = approved(&mut client).await;
    assert_eq!(answer.unwrap().text, "Done.");
    let sent = results_sent(fake.completions().last().unwrap());
    let [crashed, echoed] = sent.as_slice() else { panic!("{sent:?}") };
    assert!(crashed.contains(&CRASH_LINE.replace(CRASH_NOTE, "[DISK_NOTE]")), "{crashed}");
    assert!(!crashed.contains(CRASH_NOTE), "{crashed}");
    assert_eq!(echoed, "[TOKEN]");
    let integrations = client.integrations().await.unwrap().integrations;
    assert_eq!(integrations.first().unwrap().last_error, None);
}

#[tokio::test]
async fn integration_after_a_restart_runs_its_tool_with_the_keychain_and_the_model_log_hides_it() {
    let calls = vec![call("docs_echo", json!({ "variable": "TOKEN" }))];
    let reply = Reply::calls_then_answers(calls, "Done.");
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    add(&mut client, &named("docs", stdio(&[]))).await.unwrap();
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(listed(&mut client).await, ["docs"]);
    approved(&mut client).await.0.unwrap();
    assert_eq!(results_sent(fake.completions().last().unwrap()), ["[TOKEN]"]);
    drop(client);
    let log = daemon.model_log().await.unwrap();
    assert!(log.contains("[TOKEN]"), "the call's result never reached the log");
    assert!(!log.contains(TOKEN), "the env value is in the model log");
}
