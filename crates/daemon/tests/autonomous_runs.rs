//! Conformance: a run that goes on its own. A model step working toward a goal over several
//! turns (`workflow.run` with `max_turns`), an instruction sent to a running run
//! (`run.steer`), a standing approval (`run.approve` or `tool.decide` with `standing`), and
//! `run.cancel` while a tool runs.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::{Future, pending};

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_daemon::tools::MAX_PREAUTHORIZED_CALLS;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AddIntegrationParams, ApproveRunParams, CallGrant, CallStatus, DecideCallParams, GOAL_TOOL,
    Grade, MAX_TURNS, RunInfo, RunStatus, RunSummary, RunWorkflowParams, SaveWorkflowParams,
    ServerSpec, StepKind, StepSpec, StepStatus, ToolCallInfo, WorkflowSpec,
};
use synevyr_testkit::{
    FakeMcpHttp, FakeProvider, HttpEra, Reply, TestDaemon, at, call, code, connected_daemon,
    refusal, results_sent, tools_offered, watched,
};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// What the model step works on.
const GOAL: &str = "Work out six sevens.";

/// The instruction the tests send a running run.
const STEER: &str = "Show the arithmetic.";

/// The name the model calls the goal tool by.
const GOAL_CALLED: &str = "run_goal_met";

fn model_step() -> StepSpec {
    StepSpec {
        name: "Work".into(),
        kind: StepKind::Model,
        model: None,
        instruction: GOAL.into(),
        playbook: None,
    }
}

fn approval_step() -> StepSpec {
    StepSpec {
        name: "Check".into(),
        kind: StepKind::Approval,
        model: None,
        instruction: String::new(),
        playbook: None,
    }
}

/// Saves a workflow called `goal` with `steps`.
async fn saved(client: &mut Client, steps: Vec<StepSpec>) {
    let workflow = WorkflowSpec { name: "goal".into(), description: String::new(), steps };
    client.save_workflow(&SaveWorkflowParams { workflow, replaces: None }).await.unwrap();
}

/// Starts a run of `goal` that lets each model step take `max_turns`, and returns its number.
async fn started(client: &mut Client, max_turns: Option<u32>) -> u64 {
    let workflow = "goal".to_owned();
    let params = RunWorkflowParams { workflow, input: "six sevens".into(), max_turns };
    client.start_run(&params).await.unwrap().id
}

/// A daemon whose fake replies with `reply`, `math.calculate` at `grade`, and a run of a
/// one-model-step `goal` with `max_turns`, watched until it rests.
async fn rested(
    reply: Reply,
    grade: Grade,
    max_turns: Option<u32>,
) -> (TestDaemon, Client, FakeProvider, RunInfo) {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", grade).await.unwrap();
    saved(&mut client, vec![model_step()]).await;
    let run = started(&mut client, max_turns).await;
    let run = watched(&mut client, run).await;
    (daemon, client, fake, run)
}

/// The model's report that the goal is met, with `summary`.
fn goal_met(summary: &str) -> (String, Value) {
    call(GOAL_CALLED, json!({ "summary": summary }))
}

fn math() -> (String, Value) {
    call("math_calculate", json!({ "expression": "6*7" }))
}

/// The one step's calls.
fn calls(run: &RunInfo) -> &[ToolCallInfo] {
    &run.steps.first().unwrap().calls
}

/// Whether request `body` sends the model `text` anywhere.
fn sends(body: &Value, text: &str) -> bool {
    body.to_string().contains(text)
}

fn offers_goal(body: &Value) -> bool {
    tools_offered(body).iter().any(|tool| tool == GOAL_CALLED)
}

/// Sends run `run` [`STEER`] from a client of its own, and hands back the call once the daemon
/// has queued the instruction.
async fn steering(
    daemon: &TestDaemon,
    run: u64,
    cancel: impl Future<Output = ()> + Send + 'static,
) -> JoinHandle<Result<RunSummary, ClientError>> {
    let mut client = daemon.client().await.unwrap();
    let (queued, on_queue) = oneshot::channel::<()>();
    let mut queued = Some(queued);
    let call = tokio::spawn(async move {
        let on_queued = move |_: &RunInfo| {
            if let Some(queued) = queued.take() {
                let _ = queued.send(());
            }
        };
        client.steer_run(run, STEER, on_queued, cancel).await
    });
    on_queue.await.unwrap();
    call
}

fn standing(run: u64) -> ApproveRunParams {
    ApproveRunParams { run, approve: true, standing: true }
}

/// `tool.decide` with `standing` for the run's waiting call `call`.
fn decided_standing(call: &str) -> DecideCallParams {
    DecideCallParams { call: call.to_owned(), approve: true, standing: true }
}

#[tokio::test]
async fn workflow_run_with_a_turn_limit_ends_the_step_on_the_models_goal_report() {
    let reply = Reply::calls_then_answers(vec![goal_met("It is 42.")], "unused");
    let (_daemon, _client, fake, run) = rested(reply, Grade::G0, Some(3)).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    assert_eq!(run.steps[0].output, "It is 42.");
    let reported = &calls(&run)[0];
    assert_eq!(
        (reported.tool.as_str(), reported.status, reported.grade),
        (GOAL_TOOL, CallStatus::Done, Grade::G0)
    );
    assert_eq!(reported.arguments, json!({ "summary": "It is 42." }));
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 2, "the step's request and the check of its report");
    assert!(offers_goal(&bodies[0]), "{}", bodies[0]);
}

#[tokio::test]
async fn workflow_run_with_a_turn_limit_runs_the_calls_beside_the_goal_report() {
    let reply = Reply::calls_then_answers(vec![math(), goal_met("Worked it out.")], "unused");
    let (_daemon, _client, fake, run) = rested(reply, Grade::G0, Some(3)).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    let statuses: Vec<CallStatus> = calls(&run).iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Done, CallStatus::Done]);
    assert_eq!(calls(&run)[0].result.as_deref(), Some("42"));
    assert_eq!(run.steps[0].output, "Worked it out.");
    assert_eq!(fake.completions().len(), 2, "the step's request and the check of its report");
}

#[tokio::test]
async fn workflow_run_whose_model_never_reports_the_goal_fails_the_step_after_its_turns() {
    let reply = Reply::Text(vec!["Still working.".into()]);
    let (_daemon, _client, fake, run) = rested(reply, Grade::G0, Some(3)).await;
    assert_eq!(run.summary.status, RunStatus::Failed);
    assert_eq!(run.steps[0].status, StepStatus::Failed);
    let error = run.steps[0].error.clone().unwrap_or_default();
    assert!(error.contains("didn't report the goal met in 3 turns"), "{error}");
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 3);
    assert!(sends(&bodies[1], "Keep working toward the goal"), "{}", bodies[1]);
}

#[tokio::test]
async fn workflow_run_without_a_turn_limit_asks_once_and_offers_no_goal_tool() {
    let reply = Reply::Text(vec!["Done.".into()]);
    let (_daemon, _client, fake, run) = rested(reply, Grade::G0, None).await;
    assert_eq!((run.summary.status, run.steps[0].output.as_str()), (RunStatus::Succeeded, "Done."));
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 1);
    assert!(!offers_goal(&bodies[0]), "{}", bodies[0]);
}

#[tokio::test]
async fn workflow_run_with_a_turn_limit_out_of_range_points_at_max_turns_and_starts_nothing() {
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    saved(&mut client, vec![model_step()]).await;
    for turns in [0, MAX_TURNS + 1] {
        let workflow = "goal".to_owned();
        let params = RunWorkflowParams { workflow, input: "x".into(), max_turns: Some(turns) };
        let refused = refusal(client.start_run(&params).await);
        assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/max_turns"), "{turns} turns");
    }
    assert_eq!(client.runs(None).await.unwrap().runs, []);
}

#[tokio::test]
async fn a_goal_run_waiting_on_a_call_when_the_daemon_stops_keeps_its_turn_limit() {
    let reply = Reply::calls_then_answers(vec![math()], "It is 42.");
    let (daemon, client, fake, run) = rested(reply, Grade::G2, Some(2)).await;
    assert_eq!(run.summary.status, RunStatus::Waiting);
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run.summary.id, true).await.unwrap();
    let done = watched(&mut client, run.summary.id).await;
    let error = done.steps[0].error.clone().unwrap_or_default();
    assert!(error.contains("didn't report the goal met in 2 turns"), "{error}");
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 2);
    assert!(offers_goal(&bodies[1]), "{}", bodies[1]);
    assert_eq!(results_sent(&bodies[1]), ["42"]);
}

#[tokio::test]
async fn run_steer_reaches_the_model_on_its_next_turn_and_answers_once_it_has() {
    let (daemon, mut client, fake, run) = rested(Reply::six_sevens(), Grade::G2, None).await;
    let id = run.summary.id;
    let steered = steering(&daemon, id, pending()).await;
    client.approve_run(id, true).await.unwrap();
    assert_eq!(steered.await.unwrap().unwrap().id, id);
    assert_eq!(watched(&mut client, id).await.summary.status, RunStatus::Succeeded);
    let bodies = fake.completions();
    assert!(!sends(&bodies[0], STEER), "{}", bodies[0]);
    assert!(sends(&bodies[1], STEER), "{}", bodies[1]);
}

#[tokio::test]
async fn run_steer_cancelled_before_the_model_reads_it_takes_the_instruction_back() {
    let (daemon, mut client, fake, run) = rested(Reply::six_sevens(), Grade::G2, None).await;
    let id = run.summary.id;
    let (stop, stopped) = oneshot::channel::<()>();
    let steered = steering(&daemon, id, async { stopped.await.unwrap_or(()) }).await;
    stop.send(()).unwrap();
    assert_eq!(code(steered.await.unwrap()), ErrorCode::CANCELLED);
    client.approve_run(id, true).await.unwrap();
    assert_eq!(watched(&mut client, id).await.summary.status, RunStatus::Succeeded);
    assert!(!sends(&fake.completions()[1], STEER));
}

#[tokio::test]
async fn run_steer_of_a_run_cancelled_before_its_model_reads_it_is_run_finished() {
    let (daemon, mut client, _fake, run) = rested(Reply::six_sevens(), Grade::G2, None).await;
    let id = run.summary.id;
    let steered = steering(&daemon, id, pending()).await;
    assert_eq!(client.cancel_run(id).await.unwrap().status, RunStatus::Cancelled);
    assert_eq!(code(steered.await.unwrap()), ErrorCode::RUN_FINISHED);
}

#[tokio::test]
async fn run_steer_refuses_a_finished_run_a_missing_run_and_a_blank_instruction() {
    let reply = Reply::Text(vec!["Done.".into()]);
    let (_daemon, mut client, _fake, run) = rested(reply, Grade::G0, None).await;
    let id = run.summary.id;
    let finished = client.steer_run(id, STEER, |_| {}, pending()).await;
    assert_eq!(code(finished), ErrorCode::RUN_FINISHED);
    assert_eq!(
        code(client.steer_run(99, STEER, |_| {}, pending()).await),
        ErrorCode::RUN_NOT_FOUND
    );
    let blank = client.steer_run(id, " \n ", |_| {}, pending()).await;
    assert_eq!(refusal(blank), at(ErrorCode::INVALID_PARAMS, "/instruction"));
}

#[tokio::test]
async fn run_approve_standing_runs_the_call_and_lets_later_g2_calls_of_the_tool_run_unasked() {
    let reply = Reply::calls_then_answers(vec![math(), math()], "It is 42.");
    let (_daemon, mut client, fake, run) = rested(reply, Grade::G2, None).await;
    let (id, first) = (run.summary.id, calls(&run)[0].id.clone());
    client.decide_run(&standing(id)).await.unwrap();
    let done = watched(&mut client, id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let granted: Vec<_> =
        calls(&done).iter().map(|call| (call.status, call.grant.clone())).collect();
    let by_standing = Some(CallGrant::Standing { call: first });
    assert_eq!(granted, [(CallStatus::Done, None), (CallStatus::Done, by_standing)]);
    assert_eq!(results_sent(&fake.completions()[1]), ["42", "42"]);
}

#[tokio::test]
async fn run_approve_standing_lets_at_most_the_preauthorized_limit_run_then_asks_again() {
    let reply = Reply::calls_then_answers(vec![math(); MAX_PREAUTHORIZED_CALLS + 2], "It is 42.");
    let (_daemon, mut client, _fake, run) = rested(reply, Grade::G2, None).await;
    let id = run.summary.id;
    client.decide_run(&standing(id)).await.unwrap();
    let rested = watched(&mut client, id).await;
    assert_eq!(rested.summary.status, RunStatus::Waiting);
    let statuses: Vec<CallStatus> = calls(&rested).iter().map(|call| call.status).collect();
    let mut expected = vec![CallStatus::Done; MAX_PREAUTHORIZED_CALLS + 1];
    expected.push(CallStatus::Waiting);
    assert_eq!(statuses, expected);
}

#[tokio::test]
async fn run_approve_standing_refuses_a_g3_call_and_leaves_it_waiting() {
    let (_daemon, mut client, _fake, run) = rested(Reply::six_sevens(), Grade::G3, None).await;
    let id = run.summary.id;
    let refused = refusal(client.decide_run(&standing(id)).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/standing"));
    let still = client.run(id).await.unwrap();
    assert_eq!(
        (still.summary.status, calls(&still)[0].status),
        (RunStatus::Waiting, CallStatus::Waiting)
    );
}

#[tokio::test]
async fn run_approve_standing_lets_no_later_call_run_once_its_tool_is_raised_to_g3() {
    let reply = Reply::CallsEveryTime(vec![math()]);
    let (_daemon, mut client, _fake, run) = rested(reply, Grade::G2, Some(3)).await;
    let id = run.summary.id;
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    client.decide_run(&standing(id)).await.unwrap();
    let rested = watched(&mut client, id).await;
    assert_eq!(rested.summary.status, RunStatus::Waiting);
    let graded: Vec<_> = calls(&rested).iter().map(|call| (call.status, call.grade)).collect();
    assert_eq!(graded, [(CallStatus::Done, Grade::G2), (CallStatus::Waiting, Grade::G3)]);
}

#[tokio::test]
async fn run_approve_standing_with_a_rejection_is_invalid_params() {
    let (_daemon, mut client, _fake, run) = rested(Reply::six_sevens(), Grade::G2, None).await;
    let params = ApproveRunParams { run: run.summary.id, approve: false, standing: true };
    assert_eq!(
        refusal(client.decide_run(&params).await),
        at(ErrorCode::INVALID_PARAMS, "/standing")
    );
}

#[tokio::test]
async fn run_approve_standing_at_an_approval_step_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    saved(&mut client, vec![approval_step()]).await;
    let id = started(&mut client, None).await;
    assert_eq!(watched(&mut client, id).await.summary.status, RunStatus::Waiting);
    let refused = refusal(client.decide_run(&standing(id)).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/standing"));
}

#[tokio::test]
async fn tool_decide_standing_of_a_run_call_lets_the_runs_later_calls_of_the_tool_run_unasked() {
    let reply = Reply::calls_then_answers(vec![math(), math()], "It is 42.");
    let (_daemon, mut client, _fake, run) = rested(reply, Grade::G2, None).await;
    let first = calls(&run)[0].id.clone();
    let decided = client.decide_call_with(&decided_standing(&first)).await.unwrap();
    assert_eq!((decided.id.as_str(), decided.status), (first.as_str(), CallStatus::Running));
    let done = watched(&mut client, run.summary.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let grants: Vec<_> = calls(&done).iter().map(|call| call.grant.clone()).collect();
    assert_eq!(grants, [None, Some(CallGrant::Standing { call: first })]);
}

#[tokio::test]
async fn tool_decide_standing_of_a_g3_run_call_is_invalid_params_and_leaves_it_waiting() {
    let (_daemon, mut client, _fake, run) = rested(Reply::six_sevens(), Grade::G3, None).await;
    let first = calls(&run)[0].id.clone();
    let refused = refusal(client.decide_call_with(&decided_standing(&first)).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/standing"));
    let still = client.run(run.summary.id).await.unwrap();
    assert_eq!(calls(&still)[0].status, CallStatus::Waiting);
}

#[tokio::test]
async fn tool_decide_standing_of_a_call_its_run_does_not_wait_on_is_refused_at_the_call() {
    let (_daemon, mut client, _fake, run) = rested(Reply::six_sevens(), Grade::G2, None).await;
    let id = run.summary.id;
    for other in [format!("r{id}-0-0-1"), format!("r{id}-0-1-0"), format!("r{id}-00-0-0")] {
        let refused = refusal(client.decide_call_with(&decided_standing(&other)).await);
        assert_eq!(refused, at(ErrorCode::CALL_NOT_WAITING, "/call"), "{other}");
    }
    let still = client.run(id).await.unwrap();
    assert_eq!(calls(&still)[0].status, CallStatus::Waiting);
    let first = calls(&still)[0].id.clone();
    client.decide_call_with(&decided_standing(&first)).await.unwrap();
    assert_eq!(watched(&mut client, id).await.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn run_approve_standing_of_a_run_not_waiting_or_missing_says_so() {
    let reply = Reply::Text(vec!["Done.".into()]);
    let (_daemon, mut client, _fake, run) = rested(reply, Grade::G0, None).await;
    let not_waiting = client.decide_run(&standing(run.summary.id)).await;
    assert_eq!(code(not_waiting), ErrorCode::RUN_NOT_WAITING);
    assert_eq!(code(client.decide_run(&standing(99)).await), ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn run_cancel_while_a_tool_runs_stops_the_tool_and_the_run() {
    let calls_region = vec![call("web_region", json!({ "region": "north" }))];
    let reply = Reply::calls_then_answers(calls_region, "Done.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let server = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    let web = ServerSpec::Http { url: server.url(), key: None };
    let add = AddIntegrationParams { name: "web".into(), server: web };
    client.add_integration(&add, |_| {}, pending()).await.unwrap();
    client.grade_tool("web.region", Grade::G1).await.unwrap();
    server.hold_tool_calls();
    saved(&mut client, vec![model_step()]).await;
    let id = started(&mut client, None).await;
    server.call_held().await;
    assert_eq!(client.cancel_run(id).await.unwrap().status, RunStatus::Cancelled);
    server.call_dropped().await;
    let stopped = client.run(id).await.unwrap();
    assert_eq!(calls(&stopped)[0].status, CallStatus::Stopped);
    assert_eq!(fake.completions().len(), 1, "the model was asked again after the cancel");
}
