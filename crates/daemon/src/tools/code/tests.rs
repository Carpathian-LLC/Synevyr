use std::time::Duration;

use serde_json::{Value, json};
use synevyr_sandbox::python::{Ran, Source};
use synevyr_sandbox::{Ending, Folder, Outcome, Printed};

use super::{STREAM_CHARS, code_run, planned, report};
use crate::workspaces::{PythonRuntime, Workspaces};

fn printed(text: &str) -> Printed {
    Printed { bytes: text.as_bytes().to_vec(), truncated: false }
}

fn ran(ending: Ending, stdout: Printed) -> Ran {
    let outcome = Outcome {
        ending,
        stdout,
        stderr: printed(""),
        memory_refused: false,
        elapsed: Duration::from_millis(1_500),
    };
    Ran { outcome, over_limits: None }
}

#[test]
fn planned_runs_code_for_thirty_seconds_unless_told_otherwise() {
    let (source, limits) = planned(&json!({ "code": "print(1)" })).unwrap();
    assert_eq!(source, Source::Code("print(1)".into()));
    assert_eq!(limits.time, Duration::from_secs(30));
    let (source, limits) = planned(&json!({ "path": "main.py", "timeout_seconds": 120 })).unwrap();
    assert_eq!((source, limits.time), (Source::File("main.py".into()), Duration::from_secs(120)));
}

#[test]
fn planned_refuses_both_code_and_a_path_and_neither() {
    let both = planned(&json!({ "code": "print(1)", "path": "main.py" })).unwrap_err();
    assert!(both.contains("not both"), "{both}");
    let neither = planned(&json!({})).unwrap_err();
    assert!(neither.contains("`code`") && neither.contains("`path`"), "{neither}");
}

#[test]
fn planned_refuses_a_time_limit_outside_one_to_a_hundred_and_twenty_seconds() {
    for seconds in [0, 121] {
        let why = planned(&json!({ "code": "1", "timeout_seconds": seconds })).unwrap_err();
        assert!(why.contains("120"), "{why}");
    }
}

#[test]
fn report_of_an_exit_carries_its_code_and_what_it_printed() {
    let shown = report(ran(Ending::Exited(3), printed("done\n")));
    assert_eq!(
        (&shown["ending"], &shown["exit_code"], &shown["stdout"], &shown["milliseconds"]),
        (&json!("exited"), &json!(3), &json!("done\n"), &json!(1_500))
    );
    assert_eq!(shown["stdout_truncated"], json!(false));
}

#[test]
fn report_of_a_run_out_of_time_has_no_exit_code() {
    let shown = report(ran(Ending::TimedOut, printed("")));
    assert_eq!((&shown["ending"], &shown["exit_code"]), (&json!("timed_out"), &Value::Null));
}

#[test]
fn report_cuts_each_stream_to_its_share_of_the_output_limit() {
    let shown = report(ran(Ending::Exited(0), printed(&"a".repeat(STREAM_CHARS + 1))));
    assert_eq!(shown["stdout"].as_str().unwrap().len(), STREAM_CHARS);
    assert_eq!(shown["stdout_truncated"], json!(true));
}

#[test]
fn report_marks_a_stream_the_sandbox_cut_as_truncated() {
    let cut = Printed { bytes: b"partial".to_vec(), truncated: true };
    let shown = report(ran(Ending::Exited(0), cut));
    assert_eq!(shown["stdout_truncated"], json!(true));
}

#[tokio::test]
async fn code_run_without_the_runtime_says_it_is_not_installed() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = PythonRuntime {
        archive: dir.path().join("missing.zip"),
        unpack_into: dir.path().join("runtimes"),
    };
    let workspaces = Workspaces::new(dir.path().join("workspaces"), runtime);
    let folder = workspaces.folder(1);
    let why = code_run(&workspaces, &folder, &json!({ "code": "print(1)" })).await.unwrap_err();
    assert!(why.contains("isn't installed"), "{why}");
}

#[tokio::test]
async fn code_run_of_a_workspace_file_runs_it_there() {
    let dir = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new(dir.path().to_path_buf(), PythonRuntime::fetched());
    let folder = Folder::at(dir.path().join("general"));
    folder
        .write("main.py", "import sys\nprint('to stderr', file=sys.stderr)\nsys.exit(2)\n")
        .unwrap();
    let shown = code_run(&workspaces, &folder, &json!({ "path": "main.py" })).await.unwrap();
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!((&shown["exit_code"], &shown["stderr"]), (&json!(2), &json!("to stderr\n")));
}
