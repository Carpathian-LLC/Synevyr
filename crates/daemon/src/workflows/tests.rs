use synevyr_protocol::methods::{StepKind, StepSpec, WorkflowSpec};

use super::{MAX_STEPS, checked};

fn step(name: &str, kind: StepKind) -> StepSpec {
    StepSpec { name: name.into(), kind, model: None, instruction: String::new() }
}

fn workflow(name: &str, steps: Vec<StepSpec>) -> WorkflowSpec {
    WorkflowSpec { name: name.into(), description: String::new(), steps }
}

#[test]
fn checked_trims_names_models_and_instructions() {
    let mut first = step("  Draft ", StepKind::Model);
    first.model = Some(" openai/gpt-5 ".into());
    first.instruction = "  Write it.  ".into();
    let spec = checked(workflow(" Review ", vec![first])).unwrap();
    assert_eq!(spec.name, "Review");
    let only = &spec.steps[0];
    assert_eq!((only.name.as_str(), only.model.as_deref()), ("Draft", Some("openai/gpt-5")));
    assert_eq!(only.instruction, "Write it.");
}

#[test]
fn checked_blank_model_means_the_only_model() {
    let mut first = step("Draft", StepKind::Model);
    first.model = Some("   ".into());
    assert_eq!(checked(workflow("w", vec![first])).unwrap().steps[0].model, None);
}

#[test]
fn checked_refuses_a_blank_workflow_name() {
    let why = checked(workflow("  ", vec![step("a", StepKind::Model)])).unwrap_err();
    assert!(why.contains("needs a name"), "{why}");
}

#[test]
fn checked_refuses_a_workflow_with_no_steps() {
    let why = checked(workflow("w", Vec::new())).unwrap_err();
    assert!(why.contains("at least one step"), "{why}");
}

#[test]
fn checked_refuses_more_than_the_most_steps() {
    let steps = (0..=MAX_STEPS).map(|i| step(&format!("s{i}"), StepKind::Model)).collect();
    assert!(checked(workflow("w", steps)).is_err());
}

#[test]
fn checked_refuses_a_name_with_control_characters_or_too_long() {
    assert!(checked(workflow("a\nb", vec![step("s", StepKind::Model)])).is_err());
    assert!(checked(workflow(&"x".repeat(65), vec![step("s", StepKind::Model)])).is_err());
}

#[test]
fn checked_refuses_an_approval_with_a_model() {
    let mut gate = step("Check", StepKind::Approval);
    gate.model = Some("m".into());
    let why = checked(workflow("w", vec![gate])).unwrap_err();
    assert!(why.contains("approval"), "{why}");
}
