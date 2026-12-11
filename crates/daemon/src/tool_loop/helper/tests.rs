use serde_json::json;
use synevyr_protocol::methods::HELPER_TOOL;

use super::{CALLED, spec, task_in};

#[test]
fn spec_is_the_helper_tool_by_its_model_name_and_asks_for_the_task_as_text() {
    let offered = spec();
    assert_eq!(offered.name, CALLED);
    assert_eq!(CALLED, HELPER_TOOL.replace('.', "_"));
    let schema = offered.input_schema;
    assert_eq!(schema["required"], json!(["task"]));
    assert_eq!(schema["properties"]["task"]["type"], "string");
}

#[test]
fn task_in_with_a_task_is_it_trimmed() {
    let arguments = json!({"task": " List the open ports on 10.0.0.5. "});
    assert_eq!(task_in(&arguments).as_deref(), Some("List the open ports on 10.0.0.5."));
}

#[test]
fn task_in_missing_blank_or_not_text_is_none() {
    for arguments in [json!({}), json!({"task": "  "}), json!({"task": 7})] {
        assert_eq!(task_in(&arguments), None, "{arguments}");
    }
}
