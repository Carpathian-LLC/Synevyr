//! Readers of what a test's request came to: the refusal it met, the run it rested in, each
//! call a chat made, the system message a playbook opens with, the tools a model was offered
//! and the tool results it was sent, and whether a message names a command or ends with the
//! next step. Each fails the test when the outcome isn't the kind it reads.

#![expect(
    clippy::unwrap_used,
    reason = "a reader fails the test with a panic, because a panic is how a test fails \
              (coding.md section 2)"
)]

use std::error::Error;
use std::fmt::Debug;
use std::future::{pending, ready};

use serde_json::Value;
use synevyr_client::{Client, ClientError};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{CompleteParams, CompleteResult, RunInfo, ToolCallInfo};

/// The code of the error the daemon refused with, and the param it points at, if any.
///
/// # Panics
///
/// When `result` succeeded, or failed without an answer from the daemon.
pub fn refusal<T: Debug>(result: Result<T, ClientError>) -> (ErrorCode, Option<String>) {
    let (code, field, _) = refusal_with_message(result);
    (code, field)
}

/// [`refusal`], with the message the daemon refused with last.
///
/// # Panics
///
/// When `result` succeeded, or failed without an answer from the daemon.
pub fn refusal_with_message<T: Debug>(
    result: Result<T, ClientError>,
) -> (ErrorCode, Option<String>, String) {
    let error = result.unwrap_err();
    let error = error.rpc().unwrap();
    (error.code, error.field().map(str::to_owned), error.message.clone())
}

/// What [`refusal`] returns for a refusal with `code` that points at the param `field`.
#[must_use]
pub fn at(code: ErrorCode, field: &str) -> (ErrorCode, Option<String>) {
    (code, Some(field.to_owned()))
}

/// The code of the error the daemon refused with.
///
/// # Panics
///
/// When `result` succeeded, or failed without an answer from the daemon.
pub fn code<T: Debug>(result: Result<T, ClientError>) -> ErrorCode {
    result.unwrap_err().rpc().map(|error| error.code).unwrap()
}

/// Watches run `run` until it rests, finished or waiting for a person, and returns it then.
///
/// # Panics
///
/// When the daemon refuses the watch or can't be reached.
pub async fn watched(client: &mut Client, run: u64) -> RunInfo {
    client.watch_run(run, |_| {}, pending()).await.unwrap()
}

/// The system message the playbook `name` opens with while it has no kept memories: its
/// instructions, then each skill it includes under its name.
///
/// # Panics
///
/// When the daemon can't be reached, or holds no playbook `name` or no skill it includes.
pub async fn instructions_of(client: &mut Client, name: &str) -> String {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let found = playbooks.into_iter().find(|info| info.playbook.name == name).unwrap();
    let skills = client.skills().await.unwrap().skills;
    let mut parts = vec![found.playbook.instructions];
    for included in &found.playbook.skills {
        let skill = &skills.iter().find(|info| &info.skill.name == included).unwrap().skill;
        parts.push(format!("## Skill: {}\n\n{}", skill.name, skill.text));
    }
    parts.join("\n\n")
}

/// Asks with `params` until the answer ends or `cancel` does, deciding every call that waits
/// with `approve`, and returns the answer and each call every time it changed, in order.
pub async fn conversed(
    client: &mut Client,
    params: &CompleteParams,
    approve: bool,
    cancel: impl Future<Output = ()>,
) -> (Result<CompleteResult, ClientError>, Vec<ToolCallInfo>) {
    let mut seen = Vec::new();
    let on_call = |call: &ToolCallInfo| {
        seen.push(call.clone());
        Some(ready(approve))
    };
    let result = client.converse(params, |_| {}, on_call, cancel).await;
    (result, seen)
}

/// The content of every tool result in the OpenAI-format completion request `body`, in order.
///
/// # Panics
///
/// When `body` has no message list, or a tool result has no text.
#[must_use]
pub fn results_sent(body: &Value) -> Vec<String> {
    let messages = body["messages"].as_array().unwrap();
    let results = messages.iter().filter(|message| message["role"] == "tool");
    results.map(|message| message["content"].as_str().unwrap().to_owned()).collect()
}

/// The name of every tool the OpenAI-format completion request `body` offers, as the model
/// sees it, such as `math_calculate`, in order: none when it offers no tools.
///
/// # Panics
///
/// When an offered tool has no name.
#[must_use]
pub fn tools_offered(body: &Value) -> Vec<String> {
    let tools = body.get("tools").and_then(Value::as_array).into_iter().flatten();
    let names = tools.map(|tool| tool.pointer("/function/name").and_then(Value::as_str));
    names.map(|name| name.unwrap().to_owned()).collect()
}

/// Checks that `message` names no command-line flag and no `synevyr` command. The app's
/// window shows the same text with no terminal next to it, so a flag there is no help.
///
/// # Panics
///
/// When `message` holds `--`, or `synevyr` followed by a space.
pub fn assert_names_no_command(message: &str) {
    assert!(!message.contains("--") && !message.contains("synevyr "), "{message}");
}

/// Checks that `error` ends with the step `next`, names no command, as
/// [`assert_names_no_command`] checks, and has no source. The CLI prints each source after the
/// message, so the message holds the system's reason itself, or the reason would follow the
/// step.
///
/// # Panics
///
/// When `error` ends with anything but `next`, names a command, or has a source.
pub fn assert_says_what_to_do_next(error: &dyn Error, next: &str) {
    let message = error.to_string();
    assert!(message.ends_with(next), "{message}");
    assert_names_no_command(&message);
    assert!(error.source().is_none(), "{message}: {:?}", error.source());
}
