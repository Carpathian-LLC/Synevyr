use serde_json::{Value, json};
use synevyr_protocol::methods::{
    Grade, RunInfo, RunStatus, RunStepInfo, RunSummary, StepKind, StepSpec, StepStatus,
    WorkflowSpec,
};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{Builtin, MAX_OUTPUT_CHARS, math_calculate, output_of, runs_read_output, time_now};
use crate::state::{StepResult, Store};
use crate::tools::code::{DEFAULT_SECONDS, MAX_SECONDS, MEMORY_BYTES};

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// A run of `outputs.len()` finished steps, each with its output.
fn run(outputs: &[&str]) -> RunInfo {
    let summary = RunSummary {
        id: 7,
        workflow: "sum".into(),
        controller: "app".into(),
        status: RunStatus::Succeeded,
        steps_done: u32::try_from(outputs.len()).unwrap(),
        steps_total: u32::try_from(outputs.len()).unwrap(),
        error: None,
        started_at: 0,
        finished_at: Some(1),
        started_by: None,
    };
    let step = |(position, output): (usize, &&str)| RunStepInfo {
        name: format!("Step {position}"),
        kind: StepKind::Model,
        requested_model: None,
        status: StepStatus::Done,
        provider: None,
        model: None,
        output: (*output).to_owned(),
        error: None,
        started_at: None,
        finished_at: None,
        calls: Vec::new(),
        playbook: None,
        goal_check: None,
    };
    RunInfo {
        summary,
        input: "six sevens".into(),
        steps: outputs.iter().enumerate().map(step).collect(),
    }
}

/// A store holding one run of a one-step workflow, its step done with "It is 42.", and the
/// run's number.
async fn store_with_a_run() -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    let step = StepSpec {
        name: "Count".into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Work it out.".into(),
        playbook: None,
    };
    let spec = WorkflowSpec { name: "sum".into(), description: String::new(), steps: vec![step] };
    let workflow = store.save_workflow(spec).await.unwrap();
    let run = store.start_run(&workflow, "app", "six sevens").await.unwrap();
    store.begin_step(run.id, 0, StepStatus::Running).await.unwrap();
    let done = StepResult {
        status: StepStatus::Done,
        provider: None,
        model: None,
        output: "It is 42.".into(),
        error: None,
    };
    store.end_step(run.id, 0, done).await.unwrap();
    store.finish_run(run.id, RunStatus::Succeeded, None).await.unwrap();
    (store, run.id)
}

#[test]
fn builtin_all_is_sorted_by_name_and_each_model_name_swaps_dots_for_underscores() {
    let names: Vec<&str> = Builtin::all().into_iter().map(Builtin::name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    let model_names: Vec<String> = Builtin::all().into_iter().map(Builtin::model_name).collect();
    let expected = [
        "code_run",
        "math_calculate",
        "memory_search",
        "memory_suggest",
        "runs_read_output",
        "skill_create",
        "skill_list",
        "skill_read",
        "text_decode",
        "text_diff",
        "text_encode",
        "text_hash",
        "text_regex_find",
        "text_regex_replace",
        "text_stats",
        "time_now",
        "web_fetch",
        "workspace_list",
        "workspace_read",
        "workspace_write",
    ];
    assert_eq!(model_names, expected);
}

#[test]
fn builtin_floor_is_g2_for_web_fetch_g1_for_what_writes_here_and_g0_for_the_rest() {
    let floors: Vec<Grade> = Builtin::all().into_iter().map(Builtin::floor).collect();
    let (g0, g1, g2) = (Grade::G0, Grade::G1, Grade::G2);
    let (first, text, last) = ([g1, g0, g0, g1, g0, g1, g0, g0], [g0; 7], [g0, g2, g0, g0, g1]);
    assert_eq!(floors, [first.as_slice(), &text, &last].concat());
}

#[test]
fn description_of_code_run_names_the_limits_a_run_keeps_to() {
    let described = Builtin::CodeRun.description();
    let memory = format!("{} MiB", MEMORY_BYTES >> 20);
    for limit in [DEFAULT_SECONDS.to_string(), MAX_SECONDS.to_string(), memory] {
        assert!(described.contains(&limit), "{limit} is missing from: {described}");
    }
}

#[test]
fn builtin_needs_playbook_only_for_the_memory_tools() {
    let all = Builtin::all().into_iter();
    let needing: Vec<&str> = all.filter(|tool| tool.needs_playbook()).map(Builtin::name).collect();
    assert_eq!(needing, ["memory.search", "memory.suggest"]);
}

#[test]
fn input_schema_of_every_tool_is_a_closed_object_whose_required_fields_it_describes() {
    for tool in Builtin::all() {
        let schema = tool.input_schema();
        assert_eq!(
            (&schema["type"], &schema["additionalProperties"]),
            (&json!("object"), &json!(false))
        );
        for required in schema["required"].as_array().unwrap() {
            let name = required.as_str().unwrap();
            assert!(schema["properties"][name].is_object(), "{} requires {name}", tool.name());
        }
    }
}

#[test]
fn time_now_returns_utc_text_and_unix_seconds_for_the_same_instant() {
    let now = parsed(&time_now(&json!({})).unwrap());
    let utc = now["utc"].as_str().unwrap();
    let seconds = OffsetDateTime::from_unix_timestamp(now["unix_seconds"].as_i64().unwrap());
    let seconds = seconds.unwrap().format(&Rfc3339).unwrap();
    // The text carries fractions of a second; the seconds count stops at the whole second.
    assert_eq!(utc[..19], seconds[..19]);
    assert!(utc.ends_with('Z'), "{utc}");
}

#[test]
fn time_now_returns_local_time_in_the_systems_zone_for_the_same_instant() {
    let now = parsed(&time_now(&json!({})).unwrap());
    let utc: jiff::Timestamp = now["utc"].as_str().unwrap().parse().unwrap();
    let local = now["local"].as_str().unwrap();
    assert_eq!(local.parse::<jiff::Timestamp>().unwrap(), utc, "{local}");
    let zone = jiff::tz::TimeZone::system();
    let clock: jiff::civil::DateTime = local.parse().unwrap();
    assert_eq!(clock, zone.to_datetime(utc), "{local}");
    assert_eq!(now["zone"].as_str(), zone.iana_name(), "{now}");
}

#[test]
fn time_now_with_an_argument_is_refused_naming_the_tool_and_the_argument() {
    let why = time_now(&json!({"zone": "Europe/Kyiv"})).unwrap_err();
    assert!(why.contains("time_now") && why.contains("zone"), "{why}");
}

#[test]
fn math_calculate_returns_the_value_as_text() {
    assert_eq!(math_calculate(&json!({"expression": "(2 + 3) * 4"})).unwrap(), "20");
}

#[test]
fn math_calculate_without_an_expression_is_refused_naming_the_tool() {
    let why = math_calculate(&json!({"expr": "6*7"})).unwrap_err();
    assert!(why.contains("math_calculate") && why.contains("expr"), "{why}");
}

#[test]
fn math_calculate_that_has_no_value_returns_why() {
    assert_eq!(math_calculate(&json!({"expression": ""})).unwrap_err(), "The expression is empty.");
}

#[tokio::test]
async fn runs_read_output_returns_the_run_and_every_steps_output() {
    let (store, run) = store_with_a_run().await;
    let output = parsed(&runs_read_output(&store, &json!({ "run": run })).await.unwrap());
    assert_eq!((&output["workflow"], &output["status"]), (&json!("sum"), &json!("succeeded")));
    assert_eq!(
        output["steps"],
        json!([{ "step": 0, "name": "Count", "status": "done", "output": "It is 42." }])
    );
}

#[tokio::test]
async fn runs_read_output_of_a_run_that_does_not_exist_says_so() {
    let store = Store::in_memory().unwrap();
    let why = runs_read_output(&store, &json!({"run": 9})).await.unwrap_err();
    assert_eq!(why, "There's no run 9.");
}

#[tokio::test]
async fn runs_read_output_of_a_step_past_the_last_names_the_steps_there_are() {
    let (store, run) = store_with_a_run().await;
    let why = runs_read_output(&store, &json!({ "run": run, "step": 1 })).await.unwrap_err();
    assert_eq!(why, format!("Run {run} has no step 1. Its steps count from 0 to 0."));
}

/// A workflow saved before `workflow.save` refused one without steps leaves runs with none.
#[tokio::test]
async fn runs_read_output_of_a_step_in_a_run_without_steps_says_it_has_none() {
    let store = Store::in_memory().unwrap();
    let spec = WorkflowSpec { name: "empty".into(), description: String::new(), steps: Vec::new() };
    let workflow = store.save_workflow(spec).await.unwrap();
    let run = store.start_run(&workflow, "app", "six sevens").await.unwrap().id;
    let why = runs_read_output(&store, &json!({ "run": run, "step": 0 })).await.unwrap_err();
    assert_eq!(why, format!("Run {run} has no steps, so it has no step 0."));
}

#[test]
fn output_of_one_step_leaves_the_others_out() {
    let output = output_of(&run(&["draft", "final"]), Some(1));
    assert_eq!(
        output["steps"],
        json!([{ "step": 1, "name": "Step 1", "status": "done", "output": "final" }])
    );
}

#[test]
fn output_of_steps_longer_than_the_limit_together_is_cut_at_the_limit_and_says_so() {
    let long = "a".repeat(MAX_OUTPUT_CHARS - 2);
    let output = output_of(&run(&[&long, "bcd"]), None);
    let kept: Vec<&str> = output["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["output"].as_str().unwrap())
        .collect();
    assert_eq!((kept[0].len(), kept[1]), (MAX_OUTPUT_CHARS - 2, "bc"));
    assert_eq!(output["truncated"], json!(true));
}

#[test]
fn output_of_steps_within_the_limit_is_whole() {
    assert_eq!(output_of(&run(&["draft"]), None)["truncated"], json!(false));
}
