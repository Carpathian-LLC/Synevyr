//! Conformance: a chat that goes on its own. `tool.decide` with `standing` approves a waiting
//! call and lets the later G2 calls of the same tool in that chat's answer run without asking,
//! or in every later answer of its conversation when `session.complete` names one.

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
    CallGrant, CallStatus, ChatMessage, CompleteParams, CompleteResult, DecideCallParams, Grade,
    Role, ToolCallInfo,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, WORKSPACE, at, call, connected_daemon, conversed, refusal,
    results_sent,
};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// What a chat answered, with every change to a call it saw.
type Answered = (Result<CompleteResult, ClientError>, Vec<ToolCallInfo>);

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
        workspace: Some(WORKSPACE),
    }
}

/// [`ask`] as an answer in conversation `id`.
fn ask_in(id: &str) -> CompleteParams {
    CompleteParams { conversation: Some(id.to_owned()), ..ask() }
}

fn math() -> (String, Value) {
    call("math_calculate", json!({ "expression": "6*7" }))
}

fn standing(call: &str) -> DecideCallParams {
    DecideCallParams { call: call.to_owned(), approve: true, standing: true }
}

/// A daemon whose fake replies with `reply`, with `math.calculate` at `grade`.
async fn graded(reply: Reply, grade: Grade) -> (TestDaemon, Client, FakeProvider) {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", grade).await.unwrap();
    (daemon, client, fake)
}

/// Starts `client` answering [`ask`] on a task of its own, and hands back the id of the first
/// call that waits, which the chat leaves for another connection to decide, with the chat.
/// The chat declines every later call that waits.
async fn chatting(client: Client) -> (String, JoinHandle<Answered>) {
    chatting_with(client, ask()).await
}

/// [`chatting`], answering `params`.
async fn chatting_with(
    mut client: Client,
    params: CompleteParams,
) -> (String, JoinHandle<Answered>) {
    let (first, waits) = oneshot::channel::<String>();
    let chat = tokio::spawn(async move {
        let mut first = Some(first);
        let mut seen = Vec::new();
        let on_call = |call: &ToolCallInfo| {
            seen.push(call.clone());
            let left = first.take_if(|_| call.status == CallStatus::Waiting);
            let left = left.map(|first| first.send(call.id.clone()).unwrap()).is_some();
            Some(async move { if left { pending::<bool>().await } else { false } })
        };
        let result = client.converse(&params, |_| {}, on_call, pending()).await;
        (result, seen)
    });
    (waits.await.unwrap(), chat)
}

/// Each call the chat made as it last saw it, in the order the model made them.
fn settled(seen: &[ToolCallInfo]) -> Vec<ToolCallInfo> {
    let mut calls: Vec<ToolCallInfo> = Vec::new();
    for call in seen {
        match calls.iter_mut().find(|known| known.id == call.id) {
            Some(known) => known.clone_from(call),
            None => calls.push(call.clone()),
        }
    }
    calls
}

#[tokio::test]
async fn tool_decide_standing_runs_the_call_and_lets_later_g2_calls_of_the_tool_run_unasked() {
    let reply = Reply::calls_then_answers(vec![math(), math()], "It is 42.");
    let (daemon, client, fake) = graded(reply, Grade::G2).await;
    let (first, chat) = chatting(client).await;
    let mut other = daemon.client().await.unwrap();
    let decided = other.decide_call_with(&standing(&first)).await.unwrap();
    assert_eq!((decided.id.as_str(), decided.status), (first.as_str(), CallStatus::Running));
    let (result, seen) = chat.await.unwrap();
    assert_eq!(result.unwrap().text, "It is 42.");
    let later = seen.iter().filter(|call| call.id != first);
    assert!(later.into_iter().all(|call| call.status != CallStatus::Waiting), "{seen:?}");
    let granted: Vec<_> =
        settled(&seen).into_iter().map(|call| (call.status, call.grant)).collect();
    let by_standing = Some(CallGrant::Standing { call: first });
    assert_eq!(granted, [(CallStatus::Done, None), (CallStatus::Done, by_standing)]);
    assert_eq!(results_sent(&fake.completions()[1]), ["42", "42"]);
}

#[tokio::test]
async fn tool_decide_standing_lets_at_most_the_preauthorized_limit_run_then_asks_again() {
    let reply = Reply::calls_then_answers(vec![math(); MAX_PREAUTHORIZED_CALLS + 2], "It is 42.");
    let (daemon, client, _fake) = graded(reply, Grade::G2).await;
    let (first, chat) = chatting(client).await;
    daemon.client().await.unwrap().decide_call_with(&standing(&first)).await.unwrap();
    let (result, seen) = chat.await.unwrap();
    assert_eq!(result.unwrap().text, "It is 42.");
    let statuses: Vec<CallStatus> = settled(&seen).iter().map(|call| call.status).collect();
    let mut expected = vec![CallStatus::Done; MAX_PREAUTHORIZED_CALLS + 1];
    expected.push(CallStatus::Declined);
    assert_eq!(statuses, expected);
}

#[tokio::test]
async fn tool_decide_standing_refuses_a_g3_call_and_leaves_it_waiting() {
    let (daemon, client, _fake) = graded(Reply::six_sevens(), Grade::G3).await;
    let (first, chat) = chatting(client).await;
    let mut other = daemon.client().await.unwrap();
    let refused = refusal(other.decide_call_with(&standing(&first)).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/standing"));
    assert_eq!(other.decide_call(&first, true).await.unwrap().status, CallStatus::Running);
    assert_eq!(chat.await.unwrap().0.unwrap().text, "It is 42.");
}

#[tokio::test]
async fn tool_decide_standing_with_a_decline_is_invalid_params_and_leaves_the_call_waiting() {
    let (daemon, client, _fake) = graded(Reply::six_sevens(), Grade::G2).await;
    let (first, chat) = chatting(client).await;
    let mut other = daemon.client().await.unwrap();
    let declined = DecideCallParams { call: first.clone(), approve: false, standing: true };
    let refused = refusal(other.decide_call_with(&declined).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/standing"));
    assert_eq!(other.decide_call(&first, true).await.unwrap().status, CallStatus::Running);
    assert_eq!(chat.await.unwrap().0.unwrap().text, "It is 42.");
}

#[tokio::test]
async fn tool_decide_standing_for_a_call_that_is_not_waiting_is_refused_at_the_call() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    for call in ["c-0000", "r99-0-0-0", "r1"] {
        let refused = refusal(client.decide_call_with(&standing(call)).await);
        assert_eq!(refused, at(ErrorCode::CALL_NOT_WAITING, "/call"), "{call}");
    }
}

#[tokio::test]
async fn tool_decide_standing_lets_no_later_call_run_once_its_tool_is_raised_to_g3() {
    let (daemon, client, _fake) = graded(Reply::CallsEveryTime(vec![math()]), Grade::G2).await;
    let (first, chat) = chatting(client).await;
    let mut other = daemon.client().await.unwrap();
    other.grade_tool("math.calculate", Grade::G3).await.unwrap();
    other.decide_call_with(&standing(&first)).await.unwrap();
    let (result, seen) = chat.await.unwrap();
    assert_eq!(refusal(result).0, ErrorCode::ROUND_LIMIT);
    let calls = settled(&seen);
    let later: Vec<_> =
        calls.iter().skip(1).map(|c| (c.status, c.grade, c.grant.clone())).collect();
    assert_ne!(later.len(), 0, "the model called nothing after the approval");
    assert!(later.iter().all(|call| *call == (CallStatus::Declined, Grade::G3, None)), "{later:?}");
}

#[tokio::test]
async fn tool_decide_standing_lapses_when_the_chats_answer_ends() {
    let (daemon, client, _fake) = graded(Reply::six_sevens(), Grade::G2).await;
    let (first, chat) = chatting(client).await;
    let mut other = daemon.client().await.unwrap();
    other.decide_call_with(&standing(&first)).await.unwrap();
    assert_eq!(chat.await.unwrap().0.unwrap().text, "It is 42.");
    let again = refusal(other.decide_call_with(&standing(&first)).await);
    assert_eq!(again, at(ErrorCode::CALL_NOT_WAITING, "/call"));
    let (result, seen) = conversed(&mut other, &ask(), false, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    let statuses: Vec<CallStatus> = seen.iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Waiting, CallStatus::Declined]);
}

/// Answers `params` on `client`, declining every call that waits, and hands back how each call
/// settled with its grant.
async fn granted(
    client: &mut Client,
    params: &CompleteParams,
) -> Vec<(CallStatus, Option<CallGrant>)> {
    let (result, seen) = conversed(client, params, false, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    settled(&seen).into_iter().map(|call| (call.status, call.grant)).collect()
}

#[tokio::test]
async fn tool_decide_standing_in_a_conversation_lasts_into_its_next_answer() {
    let (daemon, client, _fake) = graded(Reply::six_sevens(), Grade::G2).await;
    let (first, chat) = chatting_with(client, ask_in("talk")).await;
    let mut other = daemon.client().await.unwrap();
    other.decide_call_with(&standing(&first)).await.unwrap();
    assert_eq!(chat.await.unwrap().0.unwrap().text, "It is 42.");
    let by_standing = Some(CallGrant::Standing { call: first });
    assert_eq!(granted(&mut other, &ask_in("talk")).await, [(CallStatus::Done, by_standing)]);
}

#[tokio::test]
async fn tool_decide_standing_in_a_conversation_covers_no_other_conversation() {
    let (daemon, client, _fake) = graded(Reply::six_sevens(), Grade::G2).await;
    let (first, chat) = chatting_with(client, ask_in("talk")).await;
    let mut other = daemon.client().await.unwrap();
    other.decide_call_with(&standing(&first)).await.unwrap();
    assert_eq!(chat.await.unwrap().0.unwrap().text, "It is 42.");
    assert_eq!(granted(&mut other, &ask_in("cleared")).await, [(CallStatus::Declined, None)]);
    assert_eq!(granted(&mut other, &ask()).await, [(CallStatus::Declined, None)]);
}

#[tokio::test]
async fn tool_decide_standing_in_a_conversation_lets_at_most_the_limit_run_across_answers() {
    let reply = Reply::calls_then_answers(vec![math(); MAX_PREAUTHORIZED_CALLS], "It is 42.");
    let (daemon, client, _fake) = graded(reply, Grade::G2).await;
    let (first, chat) = chatting_with(client, ask_in("talk")).await;
    let mut other = daemon.client().await.unwrap();
    other.decide_call_with(&standing(&first)).await.unwrap();
    assert_eq!(chat.await.unwrap().0.unwrap().text, "It is 42.");
    let next = granted(&mut other, &ask_in("talk")).await;
    let ran = next.iter().filter(|(status, _)| *status == CallStatus::Done).count();
    assert_eq!(ran, 1, "{next:?}");
    assert_eq!(next.last(), Some(&(CallStatus::Declined, None)));
}
