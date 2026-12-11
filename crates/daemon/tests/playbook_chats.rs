//! Conformance: chats and Plays that take on a playbook. Its instructions go first, the model
//! is offered only its tools, and the tools it pre-authorizes run without asking a person,
//! never at G3.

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
    SavePlaybookParams,
};
use synevyr_testkit::{
    Reply, WORKSPACE, call, connected_daemon, conversed, instructions_of, model_play, refusal,
    run_of, tools_offered, watched,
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
        workspace: Some(WORKSPACE),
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
        plays: vec![],
    };
    SavePlaybookParams { playbook, replaces: None, workspace: None }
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
    assert_eq!(tools_offered(&bodies[0]), ["command_run"]);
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
    client.save_playbook(&analyst(&[], &[])).await.unwrap();
    let plain = client.complete(&ask("Analyst"), |_| {}, pending()).await.unwrap();
    assert_eq!((plain.text.as_str(), plain.no_tools), ("Hi.", true));
}

#[tokio::test]
async fn session_complete_with_a_playbook_no_one_saved_is_not_found_at_the_playbook() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["Hi.".into()])).await;
    let asked = client.complete(&ask("Auditor"), |_| {}, pending()).await;
    assert_eq!(refusal(asked), (ErrorCode::PLAYBOOK_NOT_FOUND, Some("/playbook".into())));
    assert_eq!(fake.completions(), Vec::<Value>::new());
}

#[tokio::test]
async fn playbook_run_resumed_after_restart_counts_the_preauthorized_calls_it_ran_before() {
    // The limit holds for the whole answer, so a restart hands the model no fresh allowance.
    let called = call("math_calculate", json!({"expression": "6*7"}));
    let reply = Reply::CallsEveryTime(vec![called; MAX_PREAUTHORIZED_CALLS + 1]);
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let mut counting = analyst(&["math.calculate"], &["math.calculate"]);
    counting.playbook.plays = vec![model_play("Count", "Work it out.")];
    client.save_playbook(&counting).await.unwrap();
    let run = client.run_playbook(&run_of("Analyst", "six sevens")).await.unwrap();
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
