//! Conformance: Auto (`tool.auto`), which a person sets from the app or the command line so a
//! tool's calls run without asking at any grade, and which every other client is refused. Auto
//! never shows a playbook the person's level hides, and Stop still stops a call it let run.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AddIntegrationParams, CallGrant, CallStatus, ChatMessage, CompleteParams, Grade, PlaybookSpec,
    Role, RunStatus, RunWorkflowParams, SavePlaybookParams, SaveWorkflowParams, ServerSpec,
    StepKind, StepSpec, ToolCallInfo, Wire, WorkflowSpec,
};
use synevyr_testkit::{
    FakeMcpHttp, FakeProvider, HttpEra, Reply, TestDaemon, at, call, carpathian_daemon,
    connected_daemon, conversed, refusal, results_sent, watched,
};

/// How the desktop app names itself, at a version of its own.
const APP: &str = "synevyr-app/test";

fn ask() -> CompleteParams {
    CompleteParams {
        model: None,
        messages: vec![ChatMessage {
            role: Role::User,
            content: "What is six sevens?".into(),
            echo: None,
        }],
        playbook: None,
        conversation: None,
    }
}

fn statuses(calls: &[ToolCallInfo]) -> Vec<CallStatus> {
    calls.iter().map(|call| call.status).collect()
}

/// A daemon whose fake replies with `reply`, with `math.calculate` raised to G3 and set to
/// Auto from the app.
async fn math_on_auto(reply: Reply) -> (TestDaemon, Client, FakeProvider) {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    let mut app = daemon.client_named(APP).await.unwrap();
    assert!(app.auto_tool("math.calculate", true).await.unwrap().auto);
    (daemon, client, fake)
}

/// Saves a workflow called `w` of one model step and starts a run of it.
async fn started(client: &mut Client) -> u64 {
    let step = StepSpec {
        name: "Work".into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Work out six sevens.".into(),
        playbook: None,
    };
    let workflow = WorkflowSpec { name: "w".into(), description: String::new(), steps: vec![step] };
    client.save_workflow(&SaveWorkflowParams { workflow, replaces: None }).await.unwrap();
    let params =
        RunWorkflowParams { workflow: "w".into(), input: "six sevens".into(), max_turns: None };
    client.start_run(&params).await.unwrap().id
}

#[tokio::test]
async fn tool_auto_from_the_app_sets_the_tool_and_tool_list_shows_it_at_its_grade() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut app = daemon.client_named(APP).await.unwrap();
    let set = app.auto_tool("web.fetch", true).await.unwrap();
    assert_eq!((set.name.as_str(), set.grade, set.auto), ("web.fetch", Grade::G2, true));
    let listed = daemon.client().await.unwrap().tools().await.unwrap().tools;
    let auto: Vec<&str> =
        listed.iter().filter(|tool| tool.auto).map(|tool| tool.name.as_str()).collect();
    assert_eq!(auto, ["web.fetch"]);
}

#[tokio::test]
async fn tool_auto_off_from_the_command_line_takes_the_tool_off() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut app = daemon.client_named(APP).await.unwrap();
    app.auto_tool("web.fetch", true).await.unwrap();
    let mut cli = daemon.client_named("synevyr-cli/test").await.unwrap();
    assert!(!cli.auto_tool("web.fetch", false).await.unwrap().auto);
    let listed = cli.tools().await.unwrap().tools;
    assert!(listed.iter().all(|tool| !tool.auto), "{listed:?}");
}

/// An agent's harness connects under a name of its own, so it can't put a tool on Auto or
/// take one off.
#[tokio::test]
async fn tool_auto_from_any_other_client_is_refused_at_auto_and_changes_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    daemon.client_named(APP).await.unwrap().auto_tool("time.now", true).await.unwrap();
    let mut other = daemon.client().await.unwrap();
    let on = refusal(other.auto_tool("web.fetch", true).await);
    let off = refusal(other.auto_tool("time.now", false).await);
    assert_eq!(
        [on, off],
        [at(ErrorCode::INVALID_PARAMS, "/auto"), at(ErrorCode::INVALID_PARAMS, "/auto")]
    );
    let listed = other.tools().await.unwrap().tools;
    let auto: Vec<&str> =
        listed.iter().filter(|tool| tool.auto).map(|tool| tool.name.as_str()).collect();
    assert_eq!(auto, ["time.now"]);
}

#[tokio::test]
async fn tool_auto_of_a_tool_that_does_not_exist_is_refused_at_the_tool() {
    let daemon = TestDaemon::start().await.unwrap();
    let set = daemon.client_named(APP).await.unwrap().auto_tool("files.delete", true).await;
    assert_eq!(refusal(set), at(ErrorCode::TOOL_NOT_FOUND, "/tool"));
}

/// Auto lets a call skip asking, never the level a playbook needs: a chat with a Defense
/// playbook saved while the person held Defense Team, every tool of it on Auto, finds no such
/// playbook once they've signed out, and the model is never asked.
#[tokio::test]
async fn session_complete_with_a_hidden_playbook_whose_tools_are_on_auto_is_still_refused() {
    let (daemon, mut client, carpathian) = carpathian_daemon().await;
    let fake = FakeProvider::start(Wire::OpenAi, &["m1"], Reply::six_sevens()).await.unwrap();
    fake.add_to(&mut client).await.unwrap();
    carpathian.approve_level("defense-team");
    carpathian.sign_in(&mut client).await.unwrap();
    let playbook = PlaybookSpec {
        name: "Clock watch".into(),
        description: "Keeps time on an incident.".into(),
        category: "Defense".into(),
        instructions: "Note the time of each step.".into(),
        skills: vec![],
        tools: vec!["time.now".into(), "math.calculate".into()],
        preauthorized: vec![],
        model: None,
    };
    let tools = playbook.tools.clone();
    client.save_playbook(&SavePlaybookParams { playbook, replaces: None }).await.unwrap();
    let mut app = daemon.client_named(APP).await.unwrap();
    for tool in &tools {
        app.auto_tool(tool, true).await.unwrap();
    }
    client.sign_out().await.unwrap();
    let params = CompleteParams { playbook: Some("Clock watch".into()), ..ask() };
    let refused = client.complete(&params, |_| {}, pending()).await;
    assert_eq!(refused.unwrap_err().rpc().unwrap().code, ErrorCode::PLAYBOOK_NOT_FOUND);
    assert_eq!(fake.completions(), Vec::<Value>::new());
}

#[tokio::test]
async fn session_complete_g3_call_of_a_tool_on_auto_runs_without_asking_and_says_so() {
    let (_daemon, mut client, fake) = math_on_auto(Reply::six_sevens()).await;
    let (result, seen) = conversed(&mut client, &ask(), false, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(statuses(&seen), [CallStatus::Running, CallStatus::Done]);
    let done = seen.last().unwrap();
    assert_eq!((done.grade, done.grant.clone()), (Grade::G3, Some(CallGrant::Auto)));
    assert_eq!(results_sent(&fake.completions()[1]), ["42"]);
}

#[tokio::test]
async fn session_complete_call_of_a_tool_taken_off_auto_waits_again() {
    let (daemon, mut client, _fake) = math_on_auto(Reply::six_sevens()).await;
    daemon.client_named(APP).await.unwrap().auto_tool("math.calculate", false).await.unwrap();
    let (_result, seen) = conversed(&mut client, &ask(), false, pending()).await;
    assert_eq!(statuses(&seen), [CallStatus::Waiting, CallStatus::Declined]);
    assert_eq!(seen[0].grant, None);
}

#[tokio::test]
async fn workflow_run_g3_call_of_a_tool_on_auto_runs_without_asking_and_records_it() {
    let (_daemon, mut client, _fake) = math_on_auto(Reply::six_sevens()).await;
    let id = started(&mut client).await;
    let run = watched(&mut client, id).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    let recorded: Vec<_> = run.steps[0]
        .calls
        .iter()
        .map(|call| (call.status, call.grade, call.grant.clone()))
        .collect();
    assert_eq!(recorded, [(CallStatus::Done, Grade::G3, Some(CallGrant::Auto))]);
}

/// An integration's tool starts at G3, and on Auto it runs unasked; cancelling the run still
/// stops it as it runs.
#[tokio::test]
async fn run_cancel_while_an_integration_tool_on_auto_runs_stops_the_tool_and_the_run() {
    let reply =
        Reply::calls_then_answers(vec![call("web_region", json!({ "region": "north" }))], "Done.");
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let server = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let web = ServerSpec::Http { url: server.url(), key: None };
    let add = AddIntegrationParams { name: "web".into(), server: web };
    client.add_integration(&add, |_| {}, pending()).await.unwrap();
    let region = daemon.client_named(APP).await.unwrap().auto_tool("web.region", true).await;
    assert_eq!(region.unwrap().grade, Grade::G3);
    server.hold_tool_calls();
    let id = started(&mut client).await;
    server.call_held().await;
    assert_eq!(client.cancel_run(id).await.unwrap().status, RunStatus::Cancelled);
    server.call_dropped().await;
    let stopped = client.run(id).await.unwrap();
    let call = &stopped.steps[0].calls[0];
    assert_eq!((call.status, call.grant.clone()), (CallStatus::Stopped, Some(CallGrant::Auto)));
    assert_eq!(fake.completions().len(), 1, "the model was asked again after the cancel");
}

/// Removing an integration forgets Auto with its tools, so one added again under the same name
/// asks first.
#[tokio::test]
async fn integration_remove_takes_its_tools_off_auto() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let server = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let add = AddIntegrationParams {
        name: "web".into(),
        server: ServerSpec::Http { url: server.url(), key: None },
    };
    client.add_integration(&add, |_| {}, pending()).await.unwrap();
    daemon.client_named(APP).await.unwrap().auto_tool("web.region", true).await.unwrap();
    client.remove_integration("web").await.unwrap();
    client.add_integration(&add, |_| {}, pending()).await.unwrap();
    let listed = client.tools().await.unwrap().tools;
    let region = listed.iter().find(|tool| tool.name == "web.region").unwrap();
    assert_eq!((region.grade, region.auto), (Grade::G3, false));
}
