//! Conformance: tool calls in a workflow's model steps, and a run that waits on one, across a
//! daemon restart.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::methods::{
    CallStatus, Grade, MAX_MEMORY_CHARS, PlaybookSpec, RunInfo, RunStatus, SavePlaybookParams,
    SaveWorkflowParams, StepKind, StepSpec, StepStatus, ToolCallInfo, Wire, WorkflowSpec,
    WriteMemoryParams,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, call, connected_daemon, connected_daemon_through,
    results_sent, tools_offered, watched,
};

/// A workflow called `sum` with one model step, `Count`.
fn workflow() -> SaveWorkflowParams {
    let step = StepSpec {
        name: "Count".into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Work it out.".into(),
        playbook: None,
    };
    let workflow =
        WorkflowSpec { name: "sum".into(), description: String::new(), steps: vec![step] };
    SaveWorkflowParams { workflow, replaces: None }
}

/// A daemon with an OpenAI-format fake connected, `math.calculate` at `grade`, and a run of
/// `sum` started and watched until it rests.
async fn ran(grade: Grade) -> (TestDaemon, FakeProvider, RunInfo) {
    ran_on(connected_daemon(&["m1"], Reply::six_sevens()).await, grade).await
}

/// A daemon with a Gemini-format fake offering `models` and replying [`Reply::six_sevens`],
/// connected through the `gemini` preset with a key, and a client of the daemon.
async fn on_gemini(models: &[&str]) -> (TestDaemon, Client, FakeProvider) {
    let fake = FakeProvider::start(Wire::Gemini, models, Reply::six_sevens()).await.unwrap();
    connected_daemon_through(fake, "gemini", None, Some("test-key")).await
}

/// [`ran`], on the daemon, client and fake `connected` holds.
async fn ran_on(
    connected: (TestDaemon, Client, FakeProvider),
    grade: Grade,
) -> (TestDaemon, FakeProvider, RunInfo) {
    let (daemon, mut client, fake) = connected;
    client.grade_tool("math.calculate", grade).await.unwrap();
    client.save_workflow(&workflow()).await.unwrap();
    let run = client.run_workflow("sum", "six sevens").await.unwrap();
    let rested = watched(&mut client, run.id).await;
    (daemon, fake, rested)
}

/// The one step's calls.
fn calls(run: &RunInfo) -> &[ToolCallInfo] {
    &run.steps.first().unwrap().calls
}

#[tokio::test]
async fn a_model_step_runs_its_g0_calls_and_keeps_them_on_the_step() {
    let (_daemon, fake, run) = ran(Grade::G0).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    assert_eq!(run.steps[0].output, "It is 42.");
    let call = &calls(&run)[0];
    assert_eq!((call.tool.as_str(), call.status), ("math.calculate", CallStatus::Done));
    assert_eq!(call.result.as_deref(), Some("42"));
    assert_eq!(results_sent(&fake.completions()[1]), ["42"]);
}

#[tokio::test]
async fn a_g2_call_in_a_model_step_puts_the_run_in_waiting_and_run_approve_runs_it() {
    let (daemon, fake, run) = ran(Grade::G2).await;
    assert_eq!(run.summary.status, RunStatus::Waiting);
    assert_eq!(run.steps[0].status, StepStatus::Waiting);
    assert_eq!(calls(&run)[0].status, CallStatus::Waiting);
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run.summary.id, true).await.unwrap();
    let done = watched(&mut client, run.summary.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(calls(&done)[0].status, CallStatus::Done);
    assert_eq!(results_sent(&fake.completions()[1]), ["42"]);
}

#[tokio::test]
async fn tool_decide_runs_the_call_a_run_waits_on() {
    let (daemon, _fake, run) = ran(Grade::G2).await;
    let mut client = daemon.client().await.unwrap();
    let decided = client.decide_call(&calls(&run)[0].id, true).await.unwrap();
    assert_eq!(decided.status, CallStatus::Running);
    assert_eq!(watched(&mut client, run.summary.id).await.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn a_run_waiting_on_a_call_when_the_daemon_stops_runs_it_once_approved_after_restart() {
    let (daemon, fake, run) = ran(Grade::G2).await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let reloaded = client.run(run.summary.id).await.unwrap();
    assert_eq!(reloaded.summary.status, RunStatus::Waiting);
    assert_eq!(calls(&reloaded), calls(&run));
    client.approve_run(run.summary.id, true).await.unwrap();
    let done = watched(&mut client, run.summary.id).await;
    assert_eq!(
        (done.summary.status, done.steps[0].output.as_str()),
        (RunStatus::Succeeded, "It is 42.")
    );
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 2, "the model was asked the first round again");
    assert_eq!(results_sent(&bodies[1]), ["42"]);
}

#[tokio::test]
async fn a_gemini_run_approved_after_restart_sends_the_call_back_with_its_thought_signature() {
    // Gemini 3 refuses a call of the current turn sent back without the signature it came
    // with, so the signature has to outlast the daemon that heard it.
    let (daemon, fake, run) = ran_on(on_gemini(&["m1"]).await, Grade::G2).await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run.summary.id, true).await.unwrap();
    let done = watched(&mut client, run.summary.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let sent = fake.completions().remove(1);
    let signature = sent.pointer("/contents/1/parts/0/thoughtSignature");
    assert_eq!(signature, Some(&json!("sig_0")), "{sent}");
}

/// A playbook called `Counter` that offers `math.calculate` and asks `model`, saved over the
/// one `replaces` names.
fn counter(model: &str, replaces: Option<&str>) -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: "Counter".into(),
        description: String::new(),
        category: String::new(),
        instructions: "Count.".into(),
        skills: vec![],
        tools: vec!["math.calculate".into()],
        preauthorized: vec![],
        model: Some(model.into()),
    };
    SavePlaybookParams { playbook, replaces: replaces.map(str::to_owned) }
}

/// Puts `math.calculate` at G2, saves `playbook` and a `sum` whose step takes it on, and starts
/// a run, watched until it waits on the call the model made. Returns the run's id.
async fn waiting_as(client: &mut Client, playbook: &SavePlaybookParams) -> u64 {
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    client.save_playbook(playbook).await.unwrap();
    let mut sum = workflow();
    sum.workflow.steps.first_mut().unwrap().playbook = Some(playbook.playbook.name.clone());
    client.save_workflow(&sum).await.unwrap();
    let run = client.run_workflow("sum", "six sevens").await.unwrap();
    assert_eq!(watched(client, run.id).await.summary.status, RunStatus::Waiting);
    run.id
}

/// A daemon with a Gemini fake offering `m1` and `m2`, after a run of `sum` whose step takes
/// on `Counter` waited on a call `m1` made, `Counter` moved to `m2`, the daemon restarted, and
/// the call was approved and the run finished.
async fn moved_while_waiting() -> (TestDaemon, FakeProvider) {
    let (daemon, mut client, fake) = on_gemini(&["m1", "m2"]).await;
    let run = waiting_as(&mut client, &counter("m1", None)).await;
    client.save_playbook(&counter("m2", Some("Counter"))).await.unwrap();
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run, true).await.unwrap();
    assert_eq!(watched(&mut client, run).await.summary.status, RunStatus::Succeeded);
    (daemon, fake)
}

#[tokio::test]
async fn a_run_resumed_after_its_playbook_dropped_the_tool_runs_the_call_with_the_tools_it_had() {
    // The tools an answer starts with stay for every round, across a restart too.
    let (daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    let run = waiting_as(&mut client, &counter("m1", None)).await;
    let mut timed = counter("m1", Some("Counter"));
    timed.playbook.tools = vec!["time.now".into()];
    client.save_playbook(&timed).await.unwrap();
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run, true).await.unwrap();
    let done = watched(&mut client, run).await;
    let call = &calls(&done)[0];
    assert_eq!((call.status, call.result.as_deref()), (CallStatus::Done, Some("42")));
    assert_eq!(tools_offered(&fake.completions().pop().unwrap()), ["math_calculate"]);
}

#[tokio::test]
async fn a_run_resumed_after_its_playbook_preauthorized_the_tool_runs_its_next_call_unasked() {
    // Pre-authorization follows the playbook as it is when the step picks back up.
    let called = call("math_calculate", json!({ "expression": "6*7" }));
    let reply = Reply::calls_then_answers(vec![called; 2], "It is 42.");
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], reply).await;
    let run = waiting_as(&mut client, &counter("m1", None)).await;
    let mut allowing = counter("m1", Some("Counter"));
    allowing.playbook.preauthorized = vec!["math.calculate".into()];
    client.save_playbook(&allowing).await.unwrap();
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run, true).await.unwrap();
    let done = watched(&mut client, run).await;
    let statuses: Vec<CallStatus> = calls(&done).iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Done, CallStatus::Done]);
}

/// How many memories [`resumed_briefing`] keeps for `Counter`, each [`MAX_MEMORY_CHARS`]
/// long: more than the system message has room for, so it leaves the older ones out.
const CROWD: usize = 10;

/// The tool names `tools` lists, such as `memory.search`, owned.
fn owned(tools: &[&str]) -> Vec<String> {
    tools.iter().map(|tool| (*tool).to_owned()).collect()
}

/// The system message the last round of a run sent, after the run waited on a call as
/// `Counter` offering `began_with`, `Counter` kept [`CROWD`] memories and came to offer
/// `offers_now`, the daemon restarted, and the call was approved.
async fn resumed_briefing(began_with: &[&str], offers_now: &[&str]) -> String {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    let mut playbook = counter("m1", None);
    playbook.playbook.tools = owned(began_with);
    let run = waiting_as(&mut client, &playbook).await;
    for kept in 0..CROWD {
        let text = format!("{kept:0>MAX_MEMORY_CHARS$}");
        client.write_memory(&WriteMemoryParams { playbook: "Counter".into(), text }).await.unwrap();
    }
    playbook.playbook.tools = owned(offers_now);
    playbook.replaces = Some("Counter".into());
    client.save_playbook(&playbook).await.unwrap();
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run, true).await.unwrap();
    assert_eq!(watched(&mut client, run).await.summary.status, RunStatus::Succeeded);
    let asked = fake.completions().pop().unwrap();
    asked.pointer("/messages/0/content").and_then(Value::as_str).unwrap().to_owned()
}

#[tokio::test]
async fn a_run_resumed_after_its_playbook_added_memory_search_points_the_model_nowhere_new() {
    // The model goes on with the tools the run began with, so the system message points only
    // at a tool it's offered.
    let briefing =
        resumed_briefing(&["math.calculate"], &["math.calculate", "memory.search"]).await;
    assert!(briefing.ends_with("older memories aren't listed."), "{briefing}");
}

#[tokio::test]
async fn a_run_resumed_after_its_playbook_dropped_memory_search_still_points_at_it() {
    let briefing =
        resumed_briefing(&["math.calculate", "memory.search"], &["math.calculate"]).await;
    let pointer = "older memories aren't listed. Search them with memory_search.";
    assert!(briefing.ends_with(pointer), "{briefing}");
}

#[tokio::test]
async fn a_run_resumed_after_its_playbook_moved_model_goes_on_with_the_model_that_began_it() {
    // A step stays on the model that began it, so what that model sent, here a Gemini
    // signature, goes back to it whole.
    let (_daemon, fake) = moved_while_waiting().await;
    let asked = fake.requests().into_iter().rfind(|r| r.method == "POST").unwrap();
    assert_eq!(asked.model.as_deref(), Some("m1"));
    let signature = asked.body.pointer("/contents/1/parts/0/thoughtSignature");
    assert_eq!(signature, Some(&json!("sig_0")), "{}", asked.body);
}

#[tokio::test]
async fn a_run_resumed_after_its_playbook_moved_model_logs_each_round_under_the_first_model() {
    let (daemon, _fake) = moved_while_waiting().await;
    let log = daemon.model_log().await.unwrap();
    let lines: Vec<Value> = log.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let models: Vec<(&Value, Option<&Value>)> =
        lines.iter().map(|line| (&line["model"], line.get("resumed"))).collect();
    let (m1, resumed) = (json!("m1"), json!(true));
    assert_eq!(models, [(&m1, None), (&m1, Some(&resumed)), (&m1, None)], "{log}");
}

#[tokio::test]
async fn a_run_resumed_after_the_provider_that_began_it_was_removed_fails_and_asks_no_other() {
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    let run = waiting_as(&mut client, &counter("m1", None)).await;
    let other = FakeProvider::start(Wire::OpenAi, &["m1"], Reply::six_sevens()).await.unwrap();
    other.add_through(&mut client, "ollama", Some("other"), None).await.unwrap();
    client.remove_provider("ollama").await.unwrap();
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let failed = client.run(run).await.unwrap();
    assert_eq!(failed.summary.status, RunStatus::Failed);
    assert_eq!(calls(&failed)[0].status, CallStatus::Stopped);
    let error = failed.steps[0].error.clone().unwrap_or_default();
    assert!(error.contains("ollama is no longer connected"), "{error}");
    assert!(other.completions().is_empty(), "the step moved to another provider");
}

#[tokio::test]
async fn a_run_waiting_on_a_call_declined_after_restart_goes_on_without_it() {
    let (daemon, fake, run) = ran(Grade::G2).await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.decide_call(&calls(&run)[0].id, false).await.unwrap();
    let done = watched(&mut client, run.summary.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(calls(&done)[0].status, CallStatus::Declined);
    assert!(results_sent(&fake.completions()[1])[0].contains("declined"));
}

#[tokio::test]
async fn run_cancel_while_a_call_waits_stops_the_call_and_the_run() {
    let (daemon, _fake, run) = ran(Grade::G2).await;
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.cancel_run(run.summary.id).await.unwrap().status, RunStatus::Cancelled);
    let stopped = client.run(run.summary.id).await.unwrap();
    assert_eq!(calls(&stopped)[0].status, CallStatus::Stopped);
    let decided = client.decide_call(&calls(&run)[0].id, true).await;
    let code = decided.unwrap_err().rpc().map(|e| e.code);
    assert_eq!(code, Some(synevyr_protocol::ErrorCode::CALL_NOT_WAITING));
}
