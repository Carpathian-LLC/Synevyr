//! Conformance: chats and workflow model steps that take on a playbook. Its instructions go
//! first, the model is offered only its tools, and the tools it pre-authorizes run without
//! asking a person, never at G3.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_daemon::tools::MAX_PREAUTHORIZED_CALLS;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CallStatus, ChatMessage, CompleteParams, CompleteResult, Grade, PlaybookSpec, Role, RunStatus,
    SavePlaybookParams, SaveWorkflowParams, StepKind, StepSpec, WorkflowSpec,
};
use synevyr_testkit::{
    Reply, call, connected_daemon, conversed, instructions_of, refusal, tools_offered, watched,
};

fn ask(playbook: &str) -> CompleteParams {
    CompleteParams {
        model: None,
        messages: vec![ChatMessage {
            role: Role::User,
            content: "What is six sevens?".into(),
            echo: None,
        }],
        playbook: Some(playbook.to_owned()),
        conversation: None,
    }
}

/// A playbook called Analyst offering `tools` and pre-authorizing `preauthorized`.
fn analyst(tools: &[&str], preauthorized: &[&str]) -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: "Analyst".into(),
        description: String::new(),
        category: String::new(),
        instructions: "Show your working.".into(),
        skills: vec![],
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        preauthorized: preauthorized.iter().map(|tool| (*tool).to_owned()).collect(),
        model: None,
    };
    SavePlaybookParams { playbook, replaces: None }
}

/// [`conversed`], with each call's status every time it changed, in order.
async fn decided(
    client: &mut Client,
    params: &CompleteParams,
    approve: bool,
) -> (Result<CompleteResult, ClientError>, Vec<CallStatus>) {
    let (result, seen) = conversed(client, params, approve, pending()).await;
    (result, seen.iter().map(|call| call.status).collect())
}

/// Each message of a completion request as its role and content.
fn messages(body: &Value) -> Vec<(String, String)> {
    let messages = body["messages"].as_array().unwrap();
    let text = |message: &Value, key: &str| message[key].as_str().unwrap_or_default().to_owned();
    messages.iter().map(|message| (text(message, "role"), text(message, "content"))).collect()
}

#[tokio::test]
async fn session_complete_with_a_playbook_sends_its_instructions_first_and_only_its_tools() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["Hi.".into()])).await;
    client.complete(&ask("Writer"), |_| {}, pending()).await.unwrap();
    client.save_playbook(&analyst(&["time.now", "math.calculate"], &[])).await.unwrap();
    client.complete(&ask("Analyst"), |_| {}, pending()).await.unwrap();
    let bodies = fake.completions();
    let writer = instructions_of(&mut client, "Writer").await;
    let question = ("user".to_owned(), "What is six sevens?".to_owned());
    assert_eq!(messages(&bodies[0]), [("system".to_owned(), writer), question.clone()]);
    assert!(tools_offered(&bodies[0]).is_empty(), "{:?}", bodies[0]);
    let analyst = ("system".to_owned(), "Show your working.".to_owned());
    assert_eq!(messages(&bodies[1]), [analyst, question]);
    assert_eq!(tools_offered(&bodies[1]), ["math_calculate", "time_now"]);
}

#[tokio::test]
async fn session_complete_preauthorized_g2_call_runs_without_waiting() {
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    client.save_playbook(&analyst(&["math.calculate"], &["math.calculate"])).await.unwrap();
    let (result, seen) = decided(&mut client, &ask("Analyst"), false).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(seen, [CallStatus::Running, CallStatus::Done]);
}

#[tokio::test]
async fn session_complete_g2_call_the_playbook_does_not_preauthorize_waits() {
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    client.save_playbook(&analyst(&["math.calculate"], &[])).await.unwrap();
    let (result, seen) = decided(&mut client, &ask("Analyst"), true).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(seen, [CallStatus::Waiting, CallStatus::Running, CallStatus::Done]);
}

#[tokio::test]
async fn session_complete_preauthorized_tool_raised_to_g3_after_saving_still_waits() {
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.save_playbook(&analyst(&["math.calculate"], &["math.calculate"])).await.unwrap();
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    let (result, seen) = decided(&mut client, &ask("Analyst"), false).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(seen, [CallStatus::Waiting, CallStatus::Declined]);
}

#[tokio::test]
async fn session_complete_preauthorized_tool_called_past_its_limit_waits_for_a_person() {
    let called = call("math_calculate", json!({"expression": "6*7"}));
    let calls = vec![called; MAX_PREAUTHORIZED_CALLS + 1];
    let reply = Reply::calls_then_answers(calls, "It is 42.");
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    client.save_playbook(&analyst(&["math.calculate"], &["math.calculate"])).await.unwrap();
    let (result, seen) = decided(&mut client, &ask("Analyst"), true).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    let mut expected = [CallStatus::Running, CallStatus::Done].repeat(MAX_PREAUTHORIZED_CALLS);
    expected.extend([CallStatus::Waiting, CallStatus::Running, CallStatus::Done]);
    assert_eq!(seen, expected);
}

#[tokio::test]
async fn playbook_save_keeps_a_preauthorization_of_a_tool_raised_to_g3_and_its_calls_still_wait() {
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.save_playbook(&analyst(&["math.calculate"], &["math.calculate"])).await.unwrap();
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    let mut edited = analyst(&["math.calculate"], &["math.calculate"]);
    edited.playbook.instructions = "Show every step.".into();
    edited.replaces = Some("Analyst".into());
    client.save_playbook(&edited).await.unwrap();
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let saved = playbooks.iter().find(|info| info.playbook.name == "Analyst").unwrap();
    assert_eq!(saved.playbook.preauthorized, ["math.calculate"]);
    let (result, seen) = decided(&mut client, &ask("Analyst"), false).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(seen, [CallStatus::Waiting, CallStatus::Declined]);
}

#[tokio::test]
async fn playbook_save_of_a_new_preauthorization_of_a_g3_tool_is_refused_at_it() {
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.save_playbook(&analyst(&["math.calculate"], &[])).await.unwrap();
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    let mut edited = analyst(&["math.calculate"], &["math.calculate"]);
    edited.replaces = Some("Analyst".into());
    let saved = client.save_playbook(&edited).await;
    assert_eq!(refusal(saved), (ErrorCode::INVALID_PARAMS, Some("/preauthorized/0".into())));
}

#[tokio::test]
async fn session_complete_call_of_a_tool_the_playbook_does_not_offer_fails_and_names_its_tools() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.save_playbook(&analyst(&["time.now"], &[])).await.unwrap();
    let (result, seen) = decided(&mut client, &ask("Analyst"), true).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(seen, [CallStatus::Failed]);
    let told = messages(&fake.completions()[1]);
    let (_, result) = told.iter().find(|(role, _)| role == "tool").unwrap();
    assert_eq!(result, "There's no tool named math_calculate. The tools are: time_now.");
}

#[tokio::test]
async fn session_complete_with_a_playbook_uses_its_model_unless_the_request_names_one() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1", "m2"], Reply::Text(vec!["Hi".into()])).await;
    let mut params = analyst(&[], &[]);
    params.playbook.model = Some("m2".into());
    client.save_playbook(&params).await.unwrap();
    let answer = client.complete(&ask("Analyst"), |_| {}, pending()).await.unwrap();
    assert_eq!(answer.model, "m2");
    let mut named = ask("Analyst");
    named.model = Some("m1".into());
    assert_eq!(client.complete(&named, |_| {}, pending()).await.unwrap().model, "m1");
}

#[tokio::test]
async fn session_complete_model_without_tools_and_a_playbook_with_tools_is_playbook_needs_tools() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::RefusesTools(vec!["Hi.".into()])).await;
    let first = client.complete(&ask("Researcher"), |_| {}, pending()).await;
    assert_eq!(refusal(first), (ErrorCode::PLAYBOOK_NEEDS_TOOLS, Some("/model".into())));
    let again = client.complete(&ask("Researcher"), |_| {}, pending()).await;
    let error = again.unwrap_err();
    let error = error.rpc().unwrap();
    assert_eq!(error.code, ErrorCode::PLAYBOOK_NEEDS_TOOLS);
    assert!(error.message.contains("can call tools"), "{error}");
    assert_eq!(fake.completions().len(), 1, "the model was asked again after it refused tools");
    let writer = client.complete(&ask("Writer"), |_| {}, pending()).await.unwrap();
    assert_eq!((writer.text.as_str(), writer.no_tools), ("Hi.", true));
}

#[tokio::test]
async fn session_complete_with_a_playbook_no_one_saved_is_not_found_at_the_playbook() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["Hi.".into()])).await;
    let asked = client.complete(&ask("Auditor"), |_| {}, pending()).await;
    assert_eq!(refusal(asked), (ErrorCode::PLAYBOOK_NOT_FOUND, Some("/playbook".into())));
    assert_eq!(fake.completions(), Vec::<Value>::new());
}

fn step(name: &str, kind: StepKind, instruction: &str, playbook: Option<&str>) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind,
        model: None,
        instruction: instruction.into(),
        playbook: playbook.map(str::to_owned),
    }
}

fn workflow(steps: Vec<StepSpec>, replaces: Option<&str>) -> SaveWorkflowParams {
    let workflow = WorkflowSpec { name: "review".into(), description: String::new(), steps };
    SaveWorkflowParams { workflow, replaces: replaces.map(str::to_owned) }
}

#[tokio::test]
async fn workflow_run_step_with_a_playbook_sends_its_instructions_before_the_steps() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    let draft = step("Draft", StepKind::Model, "Write it.", Some("Writer"));
    client.save_workflow(&workflow(vec![draft], None)).await.unwrap();
    let run = client.run_workflow("review", "the brief").await.unwrap();
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(done.steps[0].playbook.as_deref(), Some("Writer"));
    let writer = instructions_of(&mut client, "Writer").await;
    let sent = messages(&fake.completions()[0]);
    let expected = [("system", writer.as_str()), ("system", "Write it."), ("user", "the brief")];
    let expected = expected.map(|(role, content)| (role.to_owned(), content.to_owned()));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn workflow_run_resumed_after_restart_counts_the_preauthorized_calls_it_ran_before() {
    // The limit holds for the whole answer, so a restart hands the model no fresh allowance.
    let called = call("math_calculate", json!({"expression": "6*7"}));
    let reply = Reply::CallsEveryTime(vec![called; MAX_PREAUTHORIZED_CALLS + 1]);
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    client.save_playbook(&analyst(&["math.calculate"], &["math.calculate"])).await.unwrap();
    let count = step("Count", StepKind::Model, "Work it out.", Some("Analyst"));
    client.save_workflow(&workflow(vec![count], None)).await.unwrap();
    let run = client.run_workflow("review", "six sevens").await.unwrap();
    let waiting = watched(&mut client, run.id).await;
    assert_eq!(waiting.summary.status, RunStatus::Waiting);
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run.id, true).await.unwrap();
    let rested = watched(&mut client, run.id).await;
    let statuses: Vec<CallStatus> = rested.steps[0].calls.iter().map(|call| call.status).collect();
    let first_round = MAX_PREAUTHORIZED_CALLS + 1;
    assert_eq!(statuses[..first_round], vec![CallStatus::Done; first_round]);
    assert_eq!(statuses[first_round], CallStatus::Waiting, "{statuses:?}");
}

#[tokio::test]
async fn workflow_run_step_whose_playbook_was_removed_fails_the_step_and_says_why() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    client.save_playbook(&analyst(&[], &[])).await.unwrap();
    let check = step("Check", StepKind::Approval, "", None);
    let draft = step("Draft", StepKind::Model, "Write it.", Some("Analyst"));
    client.save_workflow(&workflow(vec![check.clone(), draft], None)).await.unwrap();
    let run = client.run_workflow("review", "the brief").await.unwrap();
    let waiting = watched(&mut client, run.id).await;
    assert_eq!(waiting.summary.status, RunStatus::Waiting);
    let plain = step("Draft", StepKind::Model, "Write it.", None);
    client.save_workflow(&workflow(vec![check, plain], Some("review"))).await.unwrap();
    client.remove_playbook("Analyst").await.unwrap();
    client.approve_run(run.id, true).await.unwrap();
    let failed = watched(&mut client, run.id).await;
    assert_eq!(failed.summary.status, RunStatus::Failed);
    let error = failed.steps[1].error.as_deref().unwrap_or_default();
    assert!(error.contains("No playbook is called Analyst"), "{error}");
    assert_eq!(fake.completions(), Vec::<Value>::new());
}

#[tokio::test]
async fn workflow_run_step_follows_a_playbook_renamed_while_the_run_waits() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    client.save_playbook(&analyst(&[], &[])).await.unwrap();
    let check = step("Check", StepKind::Approval, "", None);
    let draft = step("Draft", StepKind::Model, "Write it.", Some("Analyst"));
    client.save_workflow(&workflow(vec![check, draft], None)).await.unwrap();
    let run = client.run_workflow("review", "the brief").await.unwrap();
    let waiting = watched(&mut client, run.id).await;
    assert_eq!(waiting.summary.status, RunStatus::Waiting);
    let mut renaming = analyst(&[], &[]);
    renaming.playbook.name = "Auditor".into();
    renaming.replaces = Some("Analyst".into());
    client.save_playbook(&renaming).await.unwrap();
    // Another playbook takes the old name, so a step that kept it would take on the wrong role.
    let mut other = analyst(&[], &[]);
    other.playbook.instructions = "Guess.".into();
    client.save_playbook(&other).await.unwrap();
    client.approve_run(run.id, true).await.unwrap();
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded, "{:?}", done.steps);
    let sent = messages(&fake.completions()[0]);
    assert_eq!(sent[0], ("system".to_owned(), "Show your working.".to_owned()));
}
