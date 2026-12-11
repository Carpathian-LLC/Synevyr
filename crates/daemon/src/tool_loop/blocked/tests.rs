use serde_json::json;
use synevyr_protocol::methods::BLOCKED_TOOL;

use super::{CALLED, report_in, spec};

#[test]
fn spec_is_the_blocked_tool_by_its_model_name_and_asks_for_both_parts_as_text() {
    let offered = spec();
    assert_eq!(offered.name, CALLED);
    assert_eq!(CALLED, BLOCKED_TOOL.replace('.', "_"));
    let schema = offered.input_schema;
    assert_eq!(schema["required"], json!(["tried", "blocked"]));
    assert_eq!(schema["properties"]["tried"]["type"], "string");
    assert_eq!(schema["properties"]["blocked"]["type"], "string");
}

#[test]
fn report_in_with_what_was_tried_and_what_blocked_it_says_both() {
    let arguments = json!({"tried": " Fetched the page twice. ", "blocked": "It needs a login."});
    let expected = "The model stopped on a problem it couldn't get past.\nWhat it tried: \
                    Fetched the page twice.\nWhat blocked it: It needs a login.";
    assert_eq!(report_in(&arguments).as_deref(), Some(expected));
}

#[test]
fn report_in_missing_or_blank_on_either_part_is_none() {
    for arguments in [
        json!({"tried": "Fetched the page."}),
        json!({"blocked": "It needs a login."}),
        json!({"tried": "  ", "blocked": "It needs a login."}),
        json!({"tried": "Fetched the page.", "blocked": 7}),
    ] {
        assert_eq!(report_in(&arguments), None, "{arguments}");
    }
}
