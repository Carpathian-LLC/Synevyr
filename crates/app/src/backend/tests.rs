use std::sync::Arc;
use std::time::Duration;

use synevyr_client::ClientError;
use synevyr_daemon::MemoryStore;
use synevyr_protocol::message::to_value;
use synevyr_protocol::methods::{
    AddIntegrationParams, AddProviderParams, ChatMessage, CompleteParams, Role, RunStatus,
    SaveWorkflowParams, ServerSpec, StepKind, StepSpec, Wire, WorkflowSpec,
};
use synevyr_protocol::{ErrorCode, Home};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon};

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

/// A backend using the test daemon, as the app does when a daemon is already running.
async fn attached(daemon: &TestDaemon) -> Backend {
    Backend::start(daemon.home().clone(), Arc::new(MemoryStore::default())).await.unwrap()
}

/// A backend that never reaches a daemon, for what it does with a stream's stop.
fn unconnected() -> Backend {
    Backend {
        home: Home::at("unused"),
        secrets: Arc::new(MemoryStore::default()),
        embedded: std::sync::Mutex::new(None),
        reviving: tokio::sync::Mutex::default(),
        streams: std::sync::Mutex::default(),
    }
}

/// A save of a new workflow called `draft`, with one model step.
fn one_step() -> SaveWorkflowParams {
    let step = StepSpec {
        name: "Draft".into(),
        kind: StepKind::Model,
        model: None,
        instruction: String::new(),
        playbook: None,
    };
    let workflow =
        WorkflowSpec { name: "draft".into(), description: String::new(), steps: vec![step] };
    SaveWorkflowParams { workflow, replaces: None }
}

#[tokio::test]
async fn watch_run_passes_every_change_and_returns_the_finished_run() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake =
        FakeProvider::start(Wire::OpenAi, &["m"], Reply::Text(vec!["ok".into()])).await.unwrap();
    let backend = attached(&daemon).await;
    backend.add_provider(&ollama(&fake)).await.unwrap();
    backend.save_workflow(&one_step()).await.unwrap();
    let run = backend.run_workflow("draft", "x").await.unwrap();
    let mut changes = 0;
    let last = backend.watch_run("w1".into(), run.id, |_| changes += 1).await.unwrap();
    assert_eq!(last.summary.status, RunStatus::Succeeded);
    assert!(changes >= 1);
    assert_eq!(backend.runs(Some("draft")).await.unwrap().len(), 1);
}

#[tokio::test]
async fn cancel_stops_a_watch_and_leaves_the_run_going() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake =
        FakeProvider::start(Wire::OpenAi, &["m"], Reply::Hold(vec!["half".into()])).await.unwrap();
    let backend = Arc::new(attached(&daemon).await);
    backend.add_provider(&ollama(&fake)).await.unwrap();
    backend.save_workflow(&one_step()).await.unwrap();
    let run = backend.run_workflow("draft", "x").await.unwrap();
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
    let backend = Backend::start(home.clone(), Arc::new(MemoryStore::default())).await.unwrap();
    assert!(backend.runs_its_own_daemon());
    assert_eq!(backend.status().await.unwrap().providers, 0);
    backend.shut_down().await;
    assert!(!home.endpoint().unwrap().exists());
}

#[tokio::test]
async fn a_command_after_the_daemon_stopped_starts_a_new_one() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    let backend = Backend::start(home, Arc::new(MemoryStore::default())).await.unwrap();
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
    backend.add_provider(&ollama(&fake)).await.unwrap();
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
    backend.add_provider(&ollama(&fake)).await.unwrap();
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
    let backend = Backend::start(home, Arc::new(MemoryStore::default())).await.unwrap();
    backend.add_provider(&ollama(&fake)).await.unwrap();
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
    let mut unnamed = one_step();
    unnamed.workflow.name = " ".into();
    let error = backend.save_workflow(&unnamed).await.unwrap_err();
    let sent = to_value("workflow.save", &error).unwrap();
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
