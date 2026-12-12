use std::time::Duration;

use serde_json::{Value, json};
use synevyr_sandbox::Folder;
use tokio::time::Instant;

use super::{OUTPUT_BYTES, command_run, read_capped};

/// The program and arguments that run `script` in the system's own shell, so a test runs the
/// same on every system.
fn shell(script: &str) -> Value {
    if cfg!(windows) {
        json!({ "program": "cmd", "args": ["/C", script] })
    } else {
        json!({ "program": "sh", "args": ["-c", script] })
    }
}

/// `arguments` run in `folder`, as the model reads the result.
async fn ran(folder: &Folder, arguments: Value) -> Value {
    serde_json::from_str(&command_run(folder, &arguments).await.unwrap()).unwrap()
}

#[tokio::test]
async fn command_run_runs_in_the_workspace_folder_and_returns_what_it_printed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("marker.txt"), "x").unwrap();
    let listing = if cfg!(windows) { "dir /b" } else { "ls" };
    let output = ran(&Folder::at(dir.path()), shell(listing)).await;
    assert_eq!((&output["ending"], &output["exit_code"]), (&json!("exited"), &json!(0)));
    assert!(output["stdout"].as_str().unwrap().contains("marker.txt"), "{output}");
}

#[tokio::test]
async fn command_run_returns_the_exit_code_and_standard_error_of_a_failing_program() {
    let dir = tempfile::tempdir().unwrap();
    let output = ran(&Folder::at(dir.path()), shell("echo broke 1>&2 && exit 3")).await;
    assert_eq!((&output["ending"], &output["exit_code"]), (&json!("exited"), &json!(3)));
    assert!(output["stderr"].as_str().unwrap().contains("broke"), "{output}");
}

#[tokio::test]
async fn command_run_past_its_timeout_is_stopped_and_timed_out() {
    let dir = tempfile::tempdir().unwrap();
    let wait = if cfg!(windows) { "ping -n 30 127.0.0.1" } else { "sleep 30" };
    let mut arguments = shell(wait);
    arguments["timeout_seconds"] = json!(1);
    let output = ran(&Folder::at(dir.path()), arguments).await;
    assert_eq!((&output["ending"], &output["exit_code"]), (&json!("timed_out"), &Value::Null));
}

#[tokio::test]
async fn command_run_ends_by_its_timeout_when_a_program_it_started_holds_the_output_open() {
    let dir = tempfile::tempdir().unwrap();
    let left_running = if cfg!(windows) {
        "start /b ping -n 30 127.0.0.1 & echo started"
    } else {
        "sleep 30 & echo started"
    };
    let mut arguments = shell(left_running);
    arguments["timeout_seconds"] = json!(1);
    let bound = Duration::from_secs(10);
    let output = tokio::time::timeout(bound, ran(&Folder::at(dir.path()), arguments)).await;
    let output = output.expect("the call outlived its timeout");
    assert!(output["stdout"].as_str().unwrap().contains("started"), "{output}");
}

#[tokio::test]
async fn command_run_of_a_program_that_isnt_installed_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let missing = json!({ "program": "synevyr-no-such-program" });
    let error = command_run(&Folder::at(dir.path()), &missing).await.unwrap_err();
    assert!(error.contains("Couldn't start `synevyr-no-such-program`"), "{error}");
}

#[tokio::test]
async fn command_run_refuses_a_timeout_outside_one_to_six_hundred_seconds() {
    let dir = tempfile::tempdir().unwrap();
    for seconds in [0, 601] {
        let arguments = json!({ "program": "sh", "timeout_seconds": seconds });
        let error = command_run(&Folder::at(dir.path()), &arguments).await.unwrap_err();
        assert!(error.contains("from 1 to 600"), "{error}");
    }
}

#[tokio::test]
async fn read_capped_keeps_the_first_bytes_and_marks_the_rest_dropped() {
    let later = Instant::now() + Duration::from_secs(60);
    let long = vec![b'a'; OUTPUT_BYTES + 10];
    let (kept, truncated) = read_capped(Some(long.as_slice()), later).await;
    assert_eq!((kept.len(), truncated), (OUTPUT_BYTES, true));
    let (kept, truncated) = read_capped(Some(&b"short"[..]), later).await;
    assert_eq!((kept, truncated), (b"short".to_vec(), false));
}
