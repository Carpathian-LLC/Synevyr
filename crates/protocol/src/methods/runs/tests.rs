use serde_json::json;

use super::{
    ApproveRunParams, BLOCKED_TOOL, ClearRunsParams, GOAL_TOOL, HELPER_TOOL, ListRunsParams,
    RUN_CLEAR, RUN_DELETE, RUN_STEER, RunStatus, RunSummary, SteerRunParams,
};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::{CATALOG, RUN_APPROVE, RUN_LIST};

/// The errors the catalog lists for `method`.
fn errors(method: &str) -> &'static [ErrorCode] {
    CATALOG.iter().find(|spec| spec.name == method).map(|spec| spec.errors).unwrap_or_default()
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

/// A client from before workspaces scoped runs lists every run, as it always did.
#[test]
fn list_runs_params_workspace_is_optional_and_left_off_the_wire_when_absent() {
    let params: ListRunsParams = decode(RUN_LIST, json!({})).unwrap();
    assert_eq!(params.workspace, None);
    assert!(serde_json::to_value(&params).unwrap().get("workspace").is_none());
    let scoped = ListRunsParams { workspace: Some(7), ..params };
    assert_eq!(serde_json::to_value(scoped).unwrap()["workspace"], json!(7));
}

#[test]
fn clear_runs_params_carry_the_workspace() {
    let params: ClearRunsParams = decode(RUN_CLEAR, json!({"workspace": 3})).unwrap();
    assert_eq!(params.workspace, 3);
    assert_eq!(serde_json::to_value(params).unwrap(), json!({"workspace": 3}));
}

#[test]
fn run_delete_and_run_clear_are_in_the_catalog_with_each_error_they_answer_with() {
    assert!(errors(RUN_DELETE).contains(&ErrorCode::RUN_NOT_FOUND));
    assert!(errors(RUN_DELETE).contains(&ErrorCode::RUN_STILL_GOING));
    assert!(errors(RUN_CLEAR).contains(&ErrorCode::NOT_NEGOTIATED));
}

#[test]
fn run_approve_lists_invalid_params_for_its_standing_field() {
    assert!(errors(RUN_APPROVE).contains(&ErrorCode::INVALID_PARAMS));
}

/// A run of a playbook names its playbook and nothing else.
#[test]
fn run_summary_names_its_playbook_on_the_wire() {
    let run = RunSummary {
        id: 7,
        playbook: "Port Testing".into(),
        workflow: None,
        play: None,
        controller: "synevyr-app/0.1.0".into(),
        status: RunStatus::Running,
        steps_done: 0,
        steps_total: 2,
        error: None,
        started_at: 1,
        finished_at: None,
    };
    let value = serde_json::to_value(&run).unwrap();
    assert_eq!(value["playbook"], json!("Port Testing"));
    for gone in ["workflow", "source", "started_by", "play"] {
        assert!(value.get(gone).is_none(), "a run still sends {gone}");
    }
}

#[test]
fn list_runs_params_filter_by_playbook() {
    let params: ListRunsParams = decode(RUN_LIST, json!({"playbook": "Port Testing"})).unwrap();
    assert_eq!(params.playbook.as_deref(), Some("Port Testing"));
}

/// Clients find the model's report in a step's calls by this name, so it can't drift.
#[test]
fn goal_tool_keeps_its_wire_name() {
    assert_eq!(GOAL_TOOL, "run.goal_met");
}

/// Clients find a step's helper calls by this name, so it can't drift.
#[test]
fn helper_tool_keeps_its_wire_name() {
    assert_eq!(HELPER_TOOL, "run.start_helper");
}

/// Clients find the model's problem report in a step's calls by this name, so it can't drift.
#[test]
fn blocked_tool_keeps_its_wire_name_and_code() {
    assert_eq!(BLOCKED_TOOL, "run.blocked");
    assert_eq!(ErrorCode::STEP_BLOCKED.name(), "STEP_BLOCKED");
    assert!((1_300..1_400).contains(&ErrorCode::STEP_BLOCKED.0));
}
