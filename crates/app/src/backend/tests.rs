use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use synevyr_client::ClientError;
use synevyr_daemon::MemoryStore;
use synevyr_protocol::message::to_value;
use synevyr_protocol::methods::{
    AddIntegrationParams, AddProviderParams, ChatMessage, CompleteParams, CreateWorkspaceParams,
    Role, RunPlaybookParams, RunStatus, SavePlaybookParams, ServerSpec, Wire,
};
use synevyr_protocol::python::{ARCHIVE, BUNDLED_IN, FETCHED_IN};
use synevyr_protocol::{ErrorCode, Home};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, WORKSPACE, fetched_python, model_play, playbook_of, run_of,
};
use tauri::utils::config::Config;

use super::Backend;

/// Far longer than a cancelled answer takes to end; reached only when the cancel was lost.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

fn ollama(fake: &FakeProvider) -> AddProviderParams {
    AddProviderParams {
        catalog: "ollama".into(),
        name: None,
        base_url: Some(fake.base_url()),
        api_key: None,
    }
}

/// Adds `fake` as Ollama and makes the workspace [`WORKSPACE`] that [`hello`] asks in.
async fn ready(backend: &Backend, fake: &FakeProvider) {
    backend.add_provider(&ollama(fake)).await.unwrap();
    let params = CreateWorkspaceParams { name: "Project".into(), description: String::new() };
    assert_eq!(backend.create_workspace(&params).await.unwrap().id, WORKSPACE);
}

/// A backend for `home`, which starts its own daemon when none serves `home`.
async fn backend_for(home: Home) -> Backend {
    Backend::start(home, Arc::new(MemoryStore::default()), fetched_python()).await.unwrap()
}

/// A backend using the test daemon, as the app does when a daemon is already running.
async fn attached(daemon: &TestDaemon) -> Backend {
    backend_for(daemon.home().clone()).await
}

/// A backend that never reaches a daemon, for what it does with a stream's stop.
fn unconnected() -> Backend {
    Backend {
        home: Home::at("unused"),
        secrets: Arc::new(MemoryStore::default()),
        python: fetched_python(),
        embedded: std::sync::Mutex::new(None),
        reviving: tokio::sync::Mutex::default(),
        streams: std::sync::Mutex::default(),
    }
}

/// A save of a new playbook called `draft`, with one model Play.
fn one_play() -> SavePlaybookParams {
    playbook_of("draft", &[], vec![model_play("Draft", "Draft it.")])
}

/// A run of [`one_play`]'s playbook on `x`, each Play answering once.
fn draft_run() -> RunPlaybookParams {
    run_of("draft", "x")
}

#[tokio::test]
async fn watch_run_passes_every_change_and_returns_the_finished_run() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake =
        FakeProvider::start(Wire::OpenAi, &["m"], Reply::Text(vec!["ok".into()])).await.unwrap();
    let backend = attached(&daemon).await;
    ready(&backend, &fake).await;
    backend.save_playbook(&one_play()).await.unwrap();
    let run = backend.start_playbook_run(&draft_run()).await.unwrap();
    let mut changes = 0;
    let last = backend.watch_run("w1".into(), run.id, |_| changes += 1).await.unwrap();
    assert_eq!(last.summary.status, RunStatus::Succeeded);
    assert!(changes >= 1);
    assert_eq!(backend.runs(Some("draft"), None).await.unwrap().len(), 1);
}

#[tokio::test]
async fn cancel_stops_a_watch_and_leaves_the_run_going() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake =
        FakeProvider::start(Wire::OpenAi, &["m"], Reply::Hold(vec!["half".into()])).await.unwrap();
    let backend = Arc::new(attached(&daemon).await);
    ready(&backend, &fake).await;
    backend.save_playbook(&one_play()).await.unwrap();
    let run = backend.start_playbook_run(&draft_run()).await.unwrap();
    let (first, arrived) = tokio::sync::oneshot::channel::<()>();
    let watching = Arc::clone(&backend);
    let watch = tokio::spawn(async move {
        let mut first = Some(first);
        watching
            .watch_run("w1".into(), run.id, |_| {
                if let Some(first) = first.take() {
                    let _ = first.send(());
                }
            })
            .await
    });
    arrived.await.unwrap();
    backend.cancel("w1");
    assert_eq!(watch.await.unwrap().unwrap_err().code, ErrorCode::CANCELLED.0);
    assert_eq!(backend.run(run.id).await.unwrap().summary.status, RunStatus::Running);
    backend.cancel_run(run.id).await.unwrap();
}

fn hello() -> CompleteParams {
    CompleteParams {
        model: None,
        messages: vec![ChatMessage { role: Role::User, content: "hi".into(), echo: None }],
        playbook: None,
        conversation: None,
        workspace: Some(WORKSPACE),
    }
}

#[tokio::test]
async fn start_with_a_daemon_running_uses_it_and_leaves_it_running() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    assert!(!backend.runs_its_own_daemon());
    assert_eq!(backend.status().await.unwrap().providers, 0);
    backend.shut_down().await;
    daemon.client().await.unwrap().status().await.unwrap();
}

#[tokio::test]
async fn start_with_none_running_runs_its_own_until_shut_down() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    let backend = backend_for(home.clone()).await;
    assert!(backend.runs_its_own_daemon());
    assert_eq!(backend.status().await.unwrap().providers, 0);
    backend.shut_down().await;
    assert!(!home.endpoint().unwrap().exists());
}

#[tokio::test]
async fn a_command_after_the_daemon_stopped_starts_a_new_one() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    let backend = backend_for(home).await;
    backend.shut_down().await;
    assert!(!backend.runs_its_own_daemon());
    assert_eq!(backend.status().await.unwrap().providers, 0);
    assert!(backend.runs_its_own_daemon());
    backend.shut_down().await;
}

#[tokio::test]
async fn ask_streams_each_piece_and_returns_the_answer() {
    let daemon = TestDaemon::start().await.unwrap();
    let reply = Reply::Text(vec!["Hel".into(), "lo".into()]);
    let fake = FakeProvider::start(Wire::OpenAi, &["llama3.2"], reply).await.unwrap();
    let backend = attached(&daemon).await;
    ready(&backend, &fake).await;
    let mut pieces = Vec::new();
    let on_piece = |p: &str| pieces.push(p.to_owned());
    let answer = backend.ask("r1".into(), &hello(), on_piece, |_| {}).await.unwrap();
    assert_eq!((answer.text.as_str(), answer.model.as_str()), ("Hello", "llama3.2"));
    assert_eq!(pieces, ["Hel", "lo"]);
}

#[tokio::test]
async fn cancel_stops_an_answer_in_progress_and_the_provider_call() {
    let daemon = TestDaemon::start().await.unwrap();
    let reply = Reply::Hold(vec!["partial".into()]);
    let fake = FakeProvider::start(Wire::OpenAi, &["llama3.2"], reply).await.unwrap();
    let backend = Arc::new(attached(&daemon).await);
    ready(&backend, &fake).await;
    let (first, arrived) = tokio::sync::oneshot::channel::<()>();
    let asking = Arc::clone(&backend);
    let call = tokio::spawn(async move {
        let mut first = Some(first);
        asking
            .ask(
                "r1".into(),
                &hello(),
                |_| {
                    if let Some(first) = first.take() {
                        let _ = first.send(());
                    }
                },
                |_| {},
            )
            .await
    });
    arrived.await.unwrap();
    backend.cancel("r1");
    let error = call.await.unwrap().unwrap_err();
    assert_eq!(error.code, ErrorCode::CANCELLED.0);
    fake.hung_up().await;
}

/// The window shows Stop as soon as it asks, which can be while the app is still starting a
/// daemon in place of one that stopped.
#[tokio::test]
async fn cancel_while_the_app_starts_a_daemon_stops_the_answer() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    let reply = Reply::Hold(vec!["partial".into()]);
    let fake = FakeProvider::start(Wire::OpenAi, &["llama3.2"], reply).await.unwrap();
    let backend = backend_for(home).await;
    ready(&backend, &fake).await;
    backend.shut_down().await;
    let starting = backend.reviving.lock().await;
    let question = hello();
    let ask = backend.ask("r1".into(), &question, |_| {}, |_| {});
    tokio::pin!(ask);
    tokio::select! {
        biased;
        _ = &mut ask => panic!("the answer ended while the app was starting a daemon"),
        () = std::future::ready(()) => {}
    }
    backend.cancel("r1");
    drop(starting);
    let ended = tokio::time::timeout(ANSWER_LIMIT, ask).await;
    let error =
        ended.expect("Stop pressed while the app was starting a daemon was lost").unwrap_err();
    assert_eq!(error.code, ErrorCode::CANCELLED.0);
    backend.shut_down().await;
}

/// The window's Stop and its ask travel separately, so Stop can reach the app first. An ask
/// listens for its stop before it connects, and a stop that is already there sends the daemon
/// `$/cancel` straight after the question.
#[tokio::test]
async fn cancel_that_arrives_before_its_ask_stops_the_ask_as_it_starts() {
    let backend = unconnected();
    backend.cancel("r1");
    let stopped = backend.stoppable("r1");
    tokio::pin!(stopped);
    tokio::select! {
        biased;
        () = &mut stopped => {}
        () = std::future::ready(()) => panic!("Stop that reached the app before its ask was lost"),
    }
}

/// The add form shows Cancel as soon as it adds, which can be while the app still reads the
/// user's shell to find the program. That read can take seconds, and nothing waits on it.
#[tokio::test]
async fn cancel_while_an_integration_is_prepared_stops_the_add_at_once() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    let never = std::future::pending::<Result<AddIntegrationParams, ClientError>>();
    let add = backend.add_integration("a1".into(), never, |_| {});
    tokio::pin!(add);
    tokio::select! {
        biased;
        _ = &mut add => panic!("the add ended while its params were prepared"),
        () = std::future::ready(()) => {}
    }
    backend.cancel("a1");
    let ended = tokio::time::timeout(ANSWER_LIMIT, add).await;
    let error = ended.expect("Cancel pressed while the add was prepared was lost").unwrap_err();
    assert_eq!(error.code, ErrorCode::CANCELLED.0);
    assert_eq!(backend.integrations().await.unwrap(), []);
}

/// An add the daemon refuses has ended, so a Stop with its request id waits for the next
/// stream to take that id, as a Stop for any other ended stream does.
#[tokio::test]
async fn add_integration_the_daemon_refuses_forgets_its_stream() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    let server = ServerSpec::Http { url: "https://mcp.example.com/mcp".into(), key: None };
    let unnamed = AddIntegrationParams { name: " ".into(), server };
    let refused = backend.add_integration("a1".into(), async { Ok(unnamed) }, |_| {}).await;
    assert_eq!(refused.unwrap_err().code, ErrorCode::INVALID_PARAMS.0);
    backend.cancel("a1");
    let stopped = backend.stoppable("a1");
    tokio::pin!(stopped);
    tokio::select! {
        biased;
        () = &mut stopped => {}
        () = std::future::ready(()) => panic!("the refused add's stream was never forgotten"),
    }
}

#[tokio::test]
async fn failed_command_carries_the_protocol_code_and_message() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    let error = backend.remove_provider("nobody").await.unwrap_err();
    assert_eq!(error.code, ErrorCode::PROVIDER_NOT_FOUND.0);
    assert!(error.message.contains("nobody"), "{}", error.message);
}

#[tokio::test]
async fn failed_save_sends_the_window_the_field_the_daemon_pointed_at() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    let mut unnamed = one_play();
    unnamed.playbook.name = " ".into();
    let error = backend.save_playbook(&unnamed).await.unwrap_err();
    let sent = to_value("playbook.save", &error).unwrap();
    assert_eq!(sent.get("field").and_then(|field| field.as_str()), Some("/name"), "{sent}");
}

#[tokio::test]
async fn failed_command_naming_no_field_sends_the_window_no_field() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    let error = backend.remove_provider("nobody").await.unwrap_err();
    let sent = to_value("provider.remove", &error).unwrap();
    assert!(sent.get("field").is_none(), "{sent}");
}

/// The window reuses a request id when it follows a run again, so a stream can end after a
/// newer one with the same id has started.
#[tokio::test]
async fn stream_ending_leaves_a_newer_stream_with_the_same_request_running() {
    let backend = unconnected();
    let older = backend.stoppable("w1");
    let newer = backend.stoppable("w1");
    drop(older);
    backend.forget_stream("w1");
    tokio::pin!(newer);
    tokio::select! {
        biased;
        () = &mut newer => panic!("the older stream ending stopped the newer one"),
        () = std::future::ready(()) => {}
    }
    backend.cancel("w1");
    newer.await;
}

#[tokio::test]
async fn cancel_for_an_unknown_request_does_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let backend = attached(&daemon).await;
    backend.cancel("never-sent");
    backend.status().await.unwrap();
}

const TAURI_CONFIG: &str = include_str!("../../tauri.conf.json");

/// The app hands a daemon it starts the archive in the `python` folder of its resources, so
/// the bundle puts the archive `cargo xtask python` fetched there, read as Tauri reads it.
#[test]
fn bundle_ships_the_fetched_python_archive_where_the_daemon_looks_for_it() {
    let config: Config = serde_json::from_str(TAURI_CONFIG).unwrap();
    let resources = serde_json::to_value(config.bundle.resources).unwrap();
    let fetched = format!("../../{FETCHED_IN}/{ARCHIVE}");
    assert_eq!(resources[fetched], json!(format!("{BUNDLED_IN}/{ARCHIVE}")), "{resources}");
}

const ENTITLEMENTS: &str = include_str!("../../Entitlements.plist");

/// wasmtime maps the code it compiles executable without `MAP_JIT`, which the macOS hardened
/// runtime refuses unless the app is signed with this entitlement.
#[test]
fn macos_signing_lets_the_daemon_run_the_code_it_compiles() {
    let config: Config = serde_json::from_str(TAURI_CONFIG).unwrap();
    assert_eq!(config.bundle.macos.entitlements.as_deref(), Some("Entitlements.plist"));
    let entitlement =
        "<key>com.apple.security.cs.allow-unsigned-executable-memory</key>\n\t<true/>";
    assert!(ENTITLEMENTS.contains(entitlement), "{ENTITLEMENTS}");
}

/// A build compiles the app, which copies the archive into its resources, so each build
/// fetches it first.
#[test]
fn every_build_fetches_the_python_archive_before_it_compiles() {
    let config: Config = serde_json::from_str(TAURI_CONFIG).unwrap();
    let build = serde_json::to_value(config.build.before_build_command).unwrap();
    let dev = serde_json::to_value(config.build.before_dev_command).unwrap();
    for command in [build, dev] {
        // Tauri takes a command as its script alone, or as an object that holds it.
        let script = command.as_str().or_else(|| command["script"].as_str()).unwrap_or_default();
        assert!(script.starts_with("cargo xtask python && "), "{command}");
    }
}
