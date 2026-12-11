//! Conformance: every model call leaves one line in the model log, with what was sent and the
//! clean reply, whether it came from a client or a Play in a run.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::methods::{
    ChatMessage, CompleteParams, Grade, Role, SavePlaybookParams, ToolCallInfo, Wire,
};
use synevyr_testkit::{
    FakeProvider, INPUT_TOKENS, OUTPUT_TOKENS, Reply, TestDaemon, WORKSPACE, call,
    connected_daemon_through, instructions_of, model_play, playbook_of, run_of, watched,
};

/// A key distinctive enough that finding it anywhere in the log means it leaked.
const KEY: &str = "sk-test-model-log-9f2c";

/// A daemon with a fake on `wire` offering `m1` and answering with `reply`, added through the
/// `catalog` preset as `one` with [`KEY`], and a client of the daemon.
async fn connect(wire: Wire, catalog: &str, reply: Reply) -> (TestDaemon, Client, FakeProvider) {
    let fake = FakeProvider::start(wire, &["m1"], reply).await.unwrap();
    connected_daemon_through(fake, catalog, Some("one"), Some(KEY)).await
}

fn hello() -> CompleteParams {
    CompleteParams {
        model: None,
        messages: vec![ChatMessage { role: Role::User, content: "hello".into(), echo: None }],
        playbook: None,
        conversation: None,
        workspace: Some(WORKSPACE),
    }
}

/// The log's raw lines, once the daemon stops and every pending line is written.
async fn logged(daemon: TestDaemon) -> Vec<String> {
    daemon.model_log().await.unwrap().lines().map(str::to_owned).collect()
}

fn parsed(line: &str) -> Value {
    serde_json::from_str(line).unwrap()
}

#[tokio::test]
async fn model_log_completed_call_is_one_line_with_the_clean_reply() {
    let reply = Reply::Text(vec!["Hel".into(), "lo".into()]);
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", reply).await;
    client.complete(&hello(), |_| {}, pending()).await.unwrap();
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = parsed(&lines[0]);
    assert_eq!(
        (&line["provider"], &line["model"], &line["client"]),
        (&json!("one"), &json!("m1"), &json!("synevyr-testkit/0"))
    );
    assert_eq!(line["messages"], json!([{ "role": "user", "content": "hello" }]));
    assert_eq!((&line["text"], &line["outcome"]), (&json!("Hello"), &json!("completed")));
    assert_eq!(line["finish_reason"], "stop");
    assert_eq!(
        (&line["input_tokens"], &line["output_tokens"]),
        (&json!(INPUT_TOKENS), &json!(OUTPUT_TOKENS))
    );
    assert!(line["duration_ms"].is_u64(), "{line}");
    let time = line["time"].as_str().unwrap();
    assert!(time.contains('T') && time.ends_with('Z'), "not RFC 3339 UTC: {time}");
    assert!(line.get("error").is_none() && line.get("run").is_none(), "{line}");
}

#[tokio::test]
async fn model_log_follow_up_carrying_an_echo_logs_its_messages_without_it() {
    let reply = Reply::Text(vec!["Hello".into()]);
    let (daemon, mut client, fake) = connect(Wire::OpenAi, "openai", reply).await;
    fake.thinks("Weighing it.");
    let answer = client.complete(&hello(), |_| {}, pending()).await.unwrap();
    let mut params = hello();
    params.messages.extend([
        ChatMessage { role: Role::Assistant, content: answer.text, echo: answer.echo },
        ChatMessage { role: Role::User, content: "and?".into(), echo: None },
    ]);
    client.complete(&params, |_| {}, pending()).await.unwrap();
    let sent = fake.requests().last().unwrap().body.clone();
    assert_eq!(sent.pointer("/messages/1/reasoning_content"), Some(&json!("Weighing it.")));
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        parsed(&lines[1])["messages"],
        json!([
            { "role": "user", "content": "hello" },
            { "role": "assistant", "content": "Hello" },
            { "role": "user", "content": "and?" }
        ])
    );
}

#[tokio::test]
async fn model_log_failed_call_records_the_error_the_caller_saw() {
    let reply = Reply::Status(429, "slow down".into());
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", reply).await;
    let error = client.complete(&hello(), |_| {}, pending()).await.unwrap_err();
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = parsed(&lines[0]);
    assert_eq!(line["outcome"], "failed");
    assert_eq!(line["error"].as_str(), error.rpc().map(|e| e.message.as_str()));
    assert!(line["error"].as_str().unwrap().contains("slow down"), "{line}");
}

#[tokio::test]
async fn model_log_cancelled_call_records_the_text_so_far_as_cancelled() {
    let reply = Reply::Hold(vec!["partial".into()]);
    let (daemon, mut client, fake) = connect(Wire::OpenAi, "openai", reply).await;
    let (first_piece, arrived) = tokio::sync::oneshot::channel::<()>();
    let mut signal = Some(first_piece);
    let on_delta = |_: &str| {
        if let Some(signal) = signal.take() {
            let _ = signal.send(());
        }
    };
    let result = client.complete(&hello(), on_delta, async { arrived.await.unwrap_or(()) }).await;
    assert!(result.is_err());
    fake.hung_up().await;
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = parsed(&lines[0]);
    assert_eq!((&line["outcome"], &line["text"]), (&json!("cancelled"), &json!("partial")));
}

#[tokio::test]
async fn model_log_line_holds_no_key_or_provider_address() {
    let reply = Reply::Text(vec!["hi".into()]);
    let (daemon, mut client, fake) = connect(Wire::Anthropic, "anthropic", reply).await;
    client.complete(&hello(), |_| {}, pending()).await.unwrap();
    assert_eq!(
        fake.requests().last().unwrap().headers.get("x-api-key").map(String::as_str),
        Some(KEY)
    );
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(!lines[0].contains(KEY), "{}", lines[0]);
    assert!(!lines[0].contains(&fake.base_url()), "{}", lines[0]);
    assert_eq!(parsed(&lines[0])["finish_reason"], "end_turn");
}

#[tokio::test]
async fn model_log_provider_error_that_echoes_the_key_holds_no_key() {
    let reply = Reply::Status(401, format!("Incorrect API key provided: {KEY}."));
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", reply).await;
    let error = client.complete(&hello(), |_| {}, pending()).await.unwrap_err();
    assert!(!error.to_string().contains(KEY), "{error}");
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(!lines[0].contains(KEY), "{}", lines[0]);
    assert!(lines[0].contains("Incorrect API key provided"), "{}", lines[0]);
}

/// A playbook called `review`, offering `math.calculate`, with one model Play, `Draft`.
fn review() -> SavePlaybookParams {
    playbook_of("review", &["math.calculate"], vec![model_play("Draft", "Write it.")])
}

/// Saves [`review`] and starts a run of it on "the brief", returning the run's number.
async fn review_run(client: &mut Client) -> u64 {
    client.save_playbook(&review()).await.unwrap();
    client.run_playbook(&run_of("review", "the brief")).await.unwrap().id
}

#[tokio::test]
async fn model_log_play_records_its_run_step_and_controller() {
    let reply = Reply::Text(vec!["draft".into()]);
    let (daemon, mut client, _fake) = connect(Wire::Gemini, "gemini", reply).await;
    let run = review_run(&mut client).await;
    let system = instructions_of(&mut client, "review").await;
    watched(&mut client, run).await;
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = parsed(&lines[0]);
    assert_eq!(
        (&line["run"], &line["step"], &line["step_name"], &line["client"]),
        (&json!(run), &json!(0), &json!("Draft"), &json!("synevyr-testkit/0"))
    );
    assert_eq!(
        line["messages"],
        json!([
            { "role": "system", "content": system },
            { "role": "system", "content": "Write it." },
            { "role": "user", "content": "the brief" }
        ])
    );
    assert_eq!((&line["text"], &line["finish_reason"]), (&json!("draft"), &json!("STOP")));
}

#[tokio::test]
async fn model_log_tool_round_is_one_line_each_with_that_rounds_calls_and_results() {
    let reply = Reply::six_sevens();
    let (daemon, mut client, _fake) = connect(Wire::Anthropic, "anthropic", reply).await;
    client.complete(&hello(), |_| {}, pending()).await.unwrap();
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 2, "{lines:?}");
    let (first, second) = (parsed(&lines[0]), parsed(&lines[1]));
    assert_eq!((first.get("round"), &second["round"]), (None, &json!(1)));
    assert_eq!(first["finish_reason"], "tool_use");
    let call = &first["calls"][0];
    assert_eq!(
        (&call["tool"], &call["arguments"], &call["status"], &call["result"]),
        (&json!("math.calculate"), &json!({"expression": "6*7"}), &json!("done"), &json!("42"))
    );
    assert_eq!((&second["text"], second.get("calls")), (&json!("It is 42."), None));
    let added = second["messages"].as_array().unwrap();
    let note = added[0]["content"].as_str().unwrap();
    assert_eq!((added.len(), &added[0]["role"]), (1, &json!("user")), "{second}");
    assert!(note.starts_with("You've used 1 of your 16 turns, so 15 are left."), "{note}");
}

#[tokio::test]
async fn model_log_round_resumed_after_restart_has_a_line_for_its_calls_settling() {
    let calls = vec![call("math_calculate", json!({"expression": "6*7"}))];
    let said = vec!["Working.".into()];
    let reply = Reply::Calls { said, calls, answer: vec!["It is 42.".into()] };
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", reply).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let run = review_run(&mut client).await;
    watched(&mut client, run).await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.approve_run(run, true).await.unwrap();
    watched(&mut client, run).await;
    let lines: Vec<Value> = logged(daemon).await.iter().map(|line| parsed(line)).collect();
    let resumed: Vec<&Value> = lines.iter().filter(|line| line.get("resumed").is_some()).collect();
    assert_eq!(resumed.len(), 1, "{lines:?}");
    let (line, call) = (resumed[0], &resumed[0]["calls"][0]);
    assert_eq!(
        (&line["resumed"], &line["outcome"], &line["text"]),
        (&json!(true), &json!("completed"), &json!("Working."))
    );
    assert_eq!((&call["status"], &call["result"]), (&json!("done"), &json!("42")));
}

/// The status the log's first line gives its first call.
fn first_call_status(lines: &[String]) -> Value {
    let first = parsed(lines.first().unwrap());
    first.pointer("/calls/0/status").cloned().unwrap_or(Value::Null)
}

#[tokio::test]
async fn model_log_chat_cancelled_while_a_call_waits_records_the_call_as_stopped() {
    // The client hears the call stopped, and nothing picks it back up, so the line says so too.
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut stop = Some(stop);
    let on_call = |_: &ToolCallInfo| {
        if let Some(stop) = stop.take() {
            let _ = stop.send(());
        }
        Some(pending::<bool>())
    };
    let cancel = async { stopped.await.unwrap_or(()) };
    assert!(client.converse(&hello(), |_| {}, on_call, cancel).await.is_err());
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(first_call_status(&lines), "stopped", "{lines:?}");
}

#[tokio::test]
async fn model_log_run_cancelled_while_a_call_waits_records_the_call_as_stopped() {
    // The store stops the call as the run ends, so the line says the same.
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let run = review_run(&mut client).await;
    watched(&mut client, run).await;
    client.cancel_run(run).await.unwrap();
    let lines = logged(daemon).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(first_call_status(&lines), "stopped", "{lines:?}");
}

#[tokio::test]
async fn model_log_line_of_a_chat_with_a_playbook_holds_its_instructions_first() {
    let reply = Reply::Text(vec!["Hello".into()]);
    let (daemon, mut client, _fake) = connect(Wire::OpenAi, "openai", reply).await;
    let system = instructions_of(&mut client, "Writer").await;
    let mut params = hello();
    params.playbook = Some("Writer".into());
    client.complete(&params, |_| {}, pending()).await.unwrap();
    let lines = logged(daemon).await;
    let line = parsed(&lines[0]);
    assert_eq!(
        line["messages"],
        json!([
            { "role": "system", "content": system },
            { "role": "user", "content": "hello" }
        ])
    );
}
