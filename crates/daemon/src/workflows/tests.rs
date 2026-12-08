use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{StepKind, StepSpec, WorkflowSpec};

use super::{MAX_STEPS, checked, replaced};

fn step(name: &str, kind: StepKind) -> StepSpec {
    StepSpec { name: name.into(), kind, model: None, instruction: String::new(), playbook: None }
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

/// The pointer the error from checking `spec` carries.
fn refused_field(spec: WorkflowSpec) -> Option<String> {
    checked(spec).unwrap_err().field().map(str::to_owned)
}

#[test]
fn checked_refuses_a_blank_workflow_name() {
    let why = checked(workflow("  ", vec![step("a", StepKind::Model)])).unwrap_err();
    assert_eq!(why.code, ErrorCode::INVALID_PARAMS);
    assert!(why.message.contains("needs a name"), "{why}");
}

#[test]
fn checked_blank_workflow_name_points_at_the_name() {
    let refused = refused_field(workflow("  ", vec![step("a", StepKind::Model)]));
    assert_eq!(refused.as_deref(), Some("/name"));
}

#[test]
fn checked_description_of_more_than_one_line_or_hiding_text_points_at_the_description() {
    for description in ["Two\nlines", "Tab\there", "Draft\u{202e}"] {
        let mut spec = workflow("w", vec![step("a", StepKind::Model)]);
        spec.description = description.into();
        assert_eq!(refused_field(spec).as_deref(), Some("/description"), "{description:?}");
    }
}

#[test]
fn checked_trims_the_description() {
    let mut spec = workflow("w", vec![step("a", StepKind::Model)]);
    spec.description = "  Drafts a reply.  ".into();
    assert_eq!(checked(spec).unwrap().description, "Drafts a reply.");
}

#[test]
fn replaced_is_trimmed_and_never_held_to_the_rules_for_a_new_name() {
    let long = "x".repeat(80);
    for saved in ["draft\u{202e}", "two\nlines", long.as_str()] {
        let found = replaced(Some(format!(" {saved} ")), "The workflow").unwrap();
        assert_eq!(found.as_deref(), Some(saved));
    }
    assert_eq!(replaced(None, "The workflow").unwrap(), None);
}

#[test]
fn replaced_blank_points_at_replaces() {
    let refused = replaced(Some("  ".into()), "The workflow being edited").unwrap_err();
    assert_eq!(refused.field(), Some("/replaces"));
    assert!(refused.message.contains("needs a name"), "{refused}");
}

#[test]
fn checked_refuses_a_workflow_with_no_steps() {
    let why = checked(workflow("w", Vec::new())).unwrap_err();
    assert!(why.message.contains("at least one step"), "{why}");
}

#[test]
fn checked_no_steps_points_at_the_steps() {
    assert_eq!(refused_field(workflow("w", Vec::new())).as_deref(), Some("/steps"));
}

#[test]
fn checked_refuses_more_than_the_most_steps() {
    let steps = (0..=MAX_STEPS).map(|i| step(&format!("s{i}"), StepKind::Model)).collect();
    assert_eq!(refused_field(workflow("w", steps)).as_deref(), Some("/steps"));
}

#[test]
fn checked_refuses_a_name_with_control_characters_or_too_long() {
    let refused = refused_field(workflow("a\nb", vec![step("s", StepKind::Model)]));
    assert_eq!(refused.as_deref(), Some("/name"));
    let refused = refused_field(workflow(&"x".repeat(65), vec![step("s", StepKind::Model)]));
    assert_eq!(refused.as_deref(), Some("/name"));
}

#[test]
fn checked_refused_name_is_not_repeated_in_the_reason() {
    for name in ["Contract\nreview".to_owned(), "Contract review ".repeat(5)] {
        let why = checked(workflow(&name, vec![step("s", StepKind::Model)])).unwrap_err();
        assert!(!why.message.contains(name.trim()), "{why}");
    }
}

#[test]
fn checked_blank_step_name_points_at_that_step_counting_from_zero() {
    let steps = vec![step("Draft", StepKind::Model), step(" ", StepKind::Model)];
    assert_eq!(refused_field(workflow("w", steps)).as_deref(), Some("/steps/1/name"));
}

#[test]
fn checked_refuses_an_approval_with_a_model() {
    let mut gate = step("Check", StepKind::Approval);
    gate.model = Some("m".into());
    let why = checked(workflow("w", vec![gate])).unwrap_err();
    assert!(why.message.contains("approval"), "{why}");
}

#[test]
fn checked_approval_with_a_model_points_at_its_model() {
    let mut gate = step("Check", StepKind::Approval);
    gate.model = Some("m".into());
    let steps = vec![step("Draft", StepKind::Model), gate];
    assert_eq!(refused_field(workflow("w", steps)).as_deref(), Some("/steps/1/model"));
}

#[test]
fn checked_trims_a_steps_playbook_and_a_blank_one_means_none() {
    let mut first = step("Draft", StepKind::Model);
    first.playbook = Some(" Writer ".into());
    let mut second = step("Polish", StepKind::Model);
    second.playbook = Some("  ".into());
    let spec = checked(workflow("w", vec![first, second])).unwrap();
    let playbooks: Vec<_> = spec.steps.iter().map(|s| s.playbook.as_deref()).collect();
    assert_eq!(playbooks, [Some("Writer"), None]);
}

#[test]
fn checked_approval_with_a_playbook_points_at_its_playbook() {
    let mut gate = step("Check", StepKind::Approval);
    gate.playbook = Some("Writer".into());
    let steps = vec![step("Draft", StepKind::Model), gate];
    assert_eq!(refused_field(workflow("w", steps)).as_deref(), Some("/steps/1/playbook"));
}

#[test]
fn checked_approval_with_an_instruction_points_at_its_instruction() {
    let mut gate = step("Check", StepKind::Approval);
    gate.instruction = "Look it over.".into();
    let steps = vec![step("Draft", StepKind::Model), gate];
    assert_eq!(refused_field(workflow("w", steps)).as_deref(), Some("/steps/1/instruction"));
}
