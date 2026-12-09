use serde_json::json;

use super::{ApproveRunParams, GOAL_TOOL, RUN_STEER, RunWorkflowParams, SteerRunParams};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::{CATALOG, RUN_APPROVE, WORKFLOW_RUN};

/// The errors the catalog lists for `method`.
fn errors(method: &str) -> &'static [ErrorCode] {
    CATALOG.iter().find(|spec| spec.name == method).map(|spec| spec.errors).unwrap_or_default()
}

/// A client from before turn limits sends none, and the run answers each step once.
#[test]
fn run_workflow_params_max_turns_is_optional_and_left_off_the_wire_when_absent() {
    let params: RunWorkflowParams =
        decode(WORKFLOW_RUN, json!({"workflow": "review", "input": "x"})).unwrap();
    assert_eq!(params.max_turns, None);
    let value = serde_json::to_value(&params).unwrap();
    assert_eq!(value, json!({"workflow": "review", "input": "x"}));
}

#[test]
fn run_workflow_params_max_turns_round_trips() {
    let params = RunWorkflowParams { workflow: "w".into(), input: "x".into(), max_turns: Some(8) };
    let value = serde_json::to_value(&params).unwrap();
    assert_eq!(value["max_turns"], json!(8));
    assert_eq!(serde_json::from_value::<RunWorkflowParams>(value).unwrap(), params);
}

/// A client from before standing approvals approves one call, as it always did.
#[test]
fn approve_run_params_standing_is_optional_and_left_off_the_wire_when_false() {
    let params: ApproveRunParams = decode(RUN_APPROVE, json!({"run": 3, "approve": true})).unwrap();
    assert!(!params.standing);
    let value = serde_json::to_value(params).unwrap();
    assert_eq!(value, json!({"run": 3, "approve": true}));
    let standing = ApproveRunParams { standing: true, ..params };
    assert_eq!(serde_json::to_value(standing).unwrap()["standing"], json!(true));
}

#[test]
fn steer_run_params_carry_the_run_and_the_instruction() {
    let wire = json!({"run": 4, "instruction": "Check the second file too."});
    let params: SteerRunParams = decode(RUN_STEER, wire.clone()).unwrap();
    assert_eq!((params.run, params.instruction.as_str()), (4, "Check the second file too."));
    assert_eq!(serde_json::to_value(&params).unwrap(), wire);
}

#[test]
fn run_steer_is_in_the_catalog_with_each_error_it_answers_with() {
    let listed = errors(RUN_STEER);
    for code in [
        ErrorCode::INVALID_PARAMS,
        ErrorCode::RUN_NOT_FOUND,
        ErrorCode::RUN_FINISHED,
        ErrorCode::CANCELLED,
    ] {
        assert!(listed.contains(&code), "run.steer leaves out {}", code.name());
    }
}

#[test]
fn workflow_run_and_run_approve_list_invalid_params_for_their_new_fields() {
    assert!(errors(WORKFLOW_RUN).contains(&ErrorCode::INVALID_PARAMS));
    assert!(errors(RUN_APPROVE).contains(&ErrorCode::INVALID_PARAMS));
}

/// Clients find the model's report in a step's calls by this name, so it can't drift.
#[test]
fn goal_tool_keeps_its_wire_name() {
    assert_eq!(GOAL_TOOL, "run.goal_met");
}
