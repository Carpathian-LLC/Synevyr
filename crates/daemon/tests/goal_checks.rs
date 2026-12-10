//! Conformance: the check a second model makes when a model step reports its goal met
//! (`workflow.run` with `max_turns`). The check asks once with no tools, and its verdict shows
//! on the step beside the model's own report.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::methods::{
    CallStatus, GoalCheck, GoalVerdict, RunInfo, RunStatus, RunWorkflowParams, SaveWorkflowParams,
    StepKind, StepSpec, StepStatus, WorkflowSpec,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, call, connected_daemon, results_sent, tools_offered, watched,
};

/// The step's goal.
const GOAL: &str = "Work out six sevens.";

/// What the step works on.
const INPUT: &str = "six sevens";

/// What the model says it did when it reports the goal met.
const SUMMARY: &str = "Multiplied six by seven: 42.";

/// A verdict the checking model writes.
fn verdict(met: bool, reason: &str) -> Reply {
    Reply::Text(vec![json!({ "met": met, "reason": reason }).to_string()])
}

/// The model's report that the goal is met.
fn goal_met() -> (String, Value) {
    call("run_goal_met", json!({ "summary": SUMMARY }))
}

/// A daemon whose model replies with `reply` to requests that offer tools and with `checker`
/// to the check, and a one-model-step run of `max_turns`, started and watched until it rests.
async fn checked(
    reply: Reply,
    checker: Reply,
    max_turns: u32,
) -> (TestDaemon, FakeProvider, RunInfo) {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    fake.without_tools(checker);
    let run = start(&mut client, max_turns).await;
    let run = watched(&mut client, run).await;
    (daemon, fake, run)
}

/// Saves a one-model-step workflow `goal` and starts a run of it with `max_turns`.
async fn start(client: &mut Client, max_turns: u32) -> u64 {
    let step = StepSpec {
        name: "Work".into(),
        kind: StepKind::Model,
        model: None,
        instruction: GOAL.into(),
        playbook: None,
    };
    let workflow =
        WorkflowSpec { name: "goal".into(), description: String::new(), steps: vec![step] };
    client.save_workflow(&SaveWorkflowParams { workflow, replaces: None }).await.unwrap();
    let params = RunWorkflowParams {
        workflow: "goal".into(),
        input: INPUT.into(),
        max_turns: Some(max_turns),
    };
    client.start_run(&params).await.unwrap().id
}

#[tokio::test]
async fn goal_report_a_check_finds_met_ends_the_step_with_the_verdict_beside_the_report() {
    let reply = Reply::calls_then_answers(vec![goal_met()], "unused");
    let (_daemon, fake, run) = checked(reply, verdict(true, "42 is six sevens."), 3).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    let step = &run.steps[0];
    assert_eq!(step.output, SUMMARY);
    let check = GoalCheck { verdict: GoalVerdict::Met, reason: "42 is six sevens.".into() };
    assert_eq!(step.goal_check, Some(check));
    assert_eq!(step.calls[0].status, CallStatus::Done);
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 2, "the step's request and the check");
    let asked = &bodies[1];
    assert!(tools_offered(asked).is_empty(), "the check offered tools: {asked}");
    for part in [GOAL, INPUT, SUMMARY] {
        assert!(asked.to_string().contains(part), "the check left out {part}: {asked}");
    }
}

#[tokio::test]
async fn goal_report_a_check_finds_not_met_sends_the_reason_back_then_fails_at_the_last_turn() {
    let reply = Reply::CallsEveryTime(vec![goal_met()]);
    let (_daemon, fake, run) = checked(reply, verdict(false, "No arithmetic shown."), 2).await;
    assert_eq!(run.summary.status, RunStatus::Failed);
    let step = &run.steps[0];
    assert_eq!(step.status, StepStatus::Failed);
    let error = step.error.clone().unwrap_or_default();
    assert!(error.contains("found it not met: No arithmetic shown."), "{error}");
    let check = GoalCheck { verdict: GoalVerdict::NotMet, reason: "No arithmetic shown.".into() };
    assert_eq!(step.goal_check, Some(check));
    let statuses: Vec<CallStatus> = step.calls.iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Failed, CallStatus::Failed]);
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 4, "two turns, each with its check");
    let sent = results_sent(&bodies[2]);
    assert!(sent.iter().any(|result| result.contains("No arithmetic shown.")), "{sent:?}");
}

#[tokio::test]
async fn goal_report_a_reply_that_isnt_a_verdict_is_unchecked_never_met() {
    let reply = Reply::calls_then_answers(vec![goal_met()], "unused");
    let checker = Reply::Text(vec!["Looks good to me.".into()]);
    let (_daemon, _fake, run) = checked(reply, checker, 3).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    let check = run.steps[0].goal_check.clone().unwrap();
    assert_eq!(check.verdict, GoalVerdict::Unchecked);
    assert!(check.reason.contains("wasn't a verdict"), "{}", check.reason);
    assert_eq!(run.steps[0].output, SUMMARY);
}

#[tokio::test]
async fn goal_report_a_failed_check_request_is_unchecked_with_why() {
    let reply = Reply::calls_then_answers(vec![goal_met()], "unused");
    let checker = Reply::Status(500, "overloaded".into());
    let (_daemon, _fake, run) = checked(reply, checker, 3).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    let check = run.steps[0].goal_check.clone().unwrap();
    assert_eq!(check.verdict, GoalVerdict::Unchecked);
    assert!(check.reason.starts_with("The check request failed:"), "{}", check.reason);
}

#[tokio::test]
async fn goal_report_cancelled_during_the_check_stops_the_check_and_the_run() {
    let reply = Reply::calls_then_answers(vec![goal_met()], "unused");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    fake.without_tools(Reply::Hold(Vec::new()));
    let run = start(&mut client, 3).await;
    fake.reply_held().await;
    client.cancel_run(run).await.unwrap();
    fake.hung_up().await;
    let run = watched(&mut client, run).await;
    assert_eq!(run.summary.status, RunStatus::Cancelled);
    assert_eq!(run.steps[0].goal_check, None);
    assert_eq!(run.steps[0].calls[0].status, CallStatus::Stopped);
}
