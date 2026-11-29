use std::collections::HashSet;

use serde_json::json;

use super::{
    AddProviderParams, CATALOG, CompleteParams, Direction, Role, RunInfo, RunStatus, RunSummary,
    StepKind, StepSpec, Wire,
};
use crate::message::decode;

#[test]
fn catalog_names_are_unique() {
    let names: HashSet<&str> = CATALOG.iter().map(|spec| spec.name).collect();
    assert_eq!(names.len(), CATALOG.len());
}

#[test]
fn catalog_notifications_have_no_result_and_requests_do() {
    for spec in CATALOG {
        let is_notification = spec.direction != Direction::Request;
        assert_eq!(spec.result == "-", is_notification, "{}", spec.name);
    }
}

#[test]
fn catalog_every_request_after_negotiation_can_fail_not_negotiated() {
    for spec in CATALOG.iter().filter(|s| s.direction == Direction::Request) {
        let first_call = spec.name == super::PROTOCOL_VERSION;
        let gated = spec.errors.contains(&crate::ErrorCode::NOT_NEGOTIATED);
        assert_eq!(gated, !first_call, "{}", spec.name);
    }
}

#[test]
fn catalog_every_request_that_calls_a_provider_can_be_cancelled() {
    for name in [super::PROVIDER_ADD, super::MODEL_LIST, super::SESSION_COMPLETE] {
        let spec = CATALOG.iter().find(|spec| spec.name == name).unwrap();
        assert!(spec.errors.contains(&crate::ErrorCode::CANCELLED), "{name}");
    }
}

#[test]
fn catalog_every_request_that_waits_on_a_run_can_be_cancelled() {
    for name in [super::RUN_WATCH, super::RUN_APPROVE, super::RUN_CANCEL] {
        let spec = CATALOG.iter().find(|spec| spec.name == name).unwrap();
        assert!(spec.errors.contains(&crate::ErrorCode::CANCELLED), "{name}");
    }
}

#[test]
fn add_provider_params_debug_never_shows_the_key() {
    let params = AddProviderParams {
        catalog: "openai".into(),
        name: None,
        base_url: None,
        api_key: Some("sk-secret-value".into()),
    };
    let shown = format!("{params:?}");
    assert!(!shown.contains("sk-secret-value") && shown.contains("<redacted>"), "{shown}");
}

#[test]
fn complete_params_model_is_optional_on_the_wire() {
    let params: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": [{"role": "user", "content": "hi"}]}))
            .unwrap();
    assert_eq!(params.model, None);
    assert_eq!(params.messages[0].role, Role::User);
}

#[test]
fn wire_names_match_how_the_platforms_write_them() {
    let names: Vec<serde_json::Value> =
        [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini]
            .iter()
            .map(|wire| serde_json::to_value(wire).unwrap())
            .collect();
    assert_eq!(
        names,
        [json!("openai"), json!("azure-openai"), json!("anthropic"), json!("gemini")]
    );
}

#[test]
fn step_spec_kind_is_lowercase_and_model_and_instruction_are_optional() {
    let step: StepSpec =
        decode(super::WORKFLOW_SAVE, json!({ "name": "Check", "kind": "approval" })).unwrap();
    assert_eq!(step.kind, StepKind::Approval);
    assert_eq!((step.model, step.instruction.as_str()), (None, ""));
}

#[test]
fn run_info_carries_the_summary_fields_at_the_top_level() {
    let summary = RunSummary {
        id: 7,
        workflow: "review".into(),
        controller: "synevyr-app/0.1.0".into(),
        status: RunStatus::Waiting,
        steps_done: 1,
        steps_total: 2,
        error: None,
        started_at: 10,
        finished_at: None,
    };
    let info = RunInfo { summary, input: "x".into(), steps: Vec::new() };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!((value["id"].clone(), value["status"].clone()), (json!(7), json!("waiting")));
    assert_eq!(serde_json::from_value::<RunInfo>(value).unwrap(), info);
}

#[test]
fn run_status_only_running_is_not_resting() {
    for status in
        [RunStatus::Waiting, RunStatus::Succeeded, RunStatus::Failed, RunStatus::Cancelled]
    {
        assert!(status.is_resting(), "{status:?}");
    }
    assert!(!RunStatus::Running.is_resting());
}
