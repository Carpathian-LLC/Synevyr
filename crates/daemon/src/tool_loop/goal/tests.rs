use serde_json::json;
use synevyr_protocol::methods::{ChatMessage, GOAL_TOOL, Role};

use super::{CALLED, instruction, spec, summary, with_brief};

fn said(role: Role, content: &str) -> ChatMessage {
    ChatMessage { role, content: content.to_owned(), echo: None }
}

#[test]
fn called_is_the_protocols_goal_tool_by_the_name_a_model_calls_it() {
    assert_eq!(CALLED, GOAL_TOOL.replace('.', "_"));
    assert_eq!(spec().name, CALLED);
}

#[test]
fn spec_requires_a_summary() {
    assert_eq!(spec().input_schema["required"], json!(["summary"]));
}

#[test]
fn with_brief_puts_the_goal_after_the_instructions_and_before_the_input() {
    let opening = vec![said(Role::System, "Fix the build."), said(Role::User, "the logs")];
    let briefed = with_brief(opening, 5);
    let roles: Vec<Role> = briefed.iter().map(|said| said.role).collect();
    assert_eq!(roles, [Role::System, Role::System, Role::User]);
    assert!(briefed[1].content.contains("up to 5 turns"), "{}", briefed[1].content);
    assert_eq!(briefed[2].content, "the logs");
}

#[test]
fn with_brief_without_instructions_puts_the_goal_first() {
    let briefed = with_brief(vec![said(Role::User, "the logs")], 3);
    assert_eq!(briefed[0].role, Role::System);
    assert_eq!(briefed[1].content, "the logs");
}

#[test]
fn instruction_of_none_is_none_and_of_several_keeps_their_order() {
    assert_eq!(instruction(&[]), None);
    let texts = ["Skip the tests.".to_owned(), "Be brief.".to_owned()];
    let message = instruction(&texts).unwrap();
    assert_eq!(message.role, Role::User);
    assert!(message.content.ends_with("Skip the tests.\n\nBe brief."), "{}", message.content);
}

#[test]
fn summary_is_trimmed_and_a_blank_or_missing_one_is_none() {
    assert_eq!(summary(&json!({"summary": "  Fixed it. "})).as_deref(), Some("Fixed it."));
    assert_eq!(summary(&json!({"summary": "  "})), None);
    assert_eq!(summary(&json!({"done": true})), None);
    assert_eq!(summary(&json!("{not json")), None);
}
