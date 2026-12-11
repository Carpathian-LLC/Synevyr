use std::collections::HashMap;

use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{Grade, PlaybookSpec};

use super::checked;
use crate::tools::Registry;

fn playbook(tools: &[&str], preauthorized: &[&str]) -> PlaybookSpec {
    PlaybookSpec {
        name: "Analyst".into(),
        description: "Reads things".into(),
        category: "Data".into(),
        instructions: "Read it closely.".into(),
        skills: vec![],
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        preauthorized: preauthorized.iter().map(|tool| (*tool).to_owned()).collect(),
        model: None,
        plays: vec![],
    }
}

/// `spec` checked as a new playbook against the built-in tools at their floors.
fn check(spec: PlaybookSpec) -> Result<PlaybookSpec, synevyr_protocol::RpcError> {
    checked(spec, &Registry::default(), &HashMap::new(), &[]).map(|checked| checked.spec)
}

/// The code and pointer the error from checking `spec` carries.
fn refused(spec: PlaybookSpec) -> (ErrorCode, Option<String>) {
    let why = check(spec).unwrap_err();
    (why.code, why.field().map(str::to_owned))
}

fn invalid(field: &str) -> (ErrorCode, Option<String>) {
    (ErrorCode::INVALID_PARAMS, Some(field.to_owned()))
}

#[test]
fn checked_trims_the_text_and_a_blank_model_means_none() {
    let mut spec = playbook(&[], &[]);
    spec.name = "  Analyst ".into();
    spec.description = " Reads things ".into();
    spec.category = " Data ".into();
    spec.instructions = "\n Read it closely. \n".into();
    spec.model = Some("  ".into());
    assert_eq!(check(spec).unwrap(), playbook(&[], &[]));
}

#[test]
fn checked_blank_category_leaves_the_playbook_uncategorized() {
    let mut spec = playbook(&[], &[]);
    spec.category = "  ".into();
    assert_eq!(check(spec).unwrap().category, "");
}

#[test]
fn checked_category_over_more_than_one_line_or_hiding_text_points_at_the_category() {
    for category in ["Data\nAnalysis", "Data\tAnalysis", "Da\u{202e}ta", "Data\u{e0041}"] {
        let mut spec = playbook(&[], &[]);
        spec.category = category.into();
        let why = check(spec).unwrap_err();
        assert_eq!((why.code, why.field()), (ErrorCode::INVALID_PARAMS, Some("/category")));
        assert_eq!(
            why.message,
            "The category has a line break, tab or other hidden character. Use one line of text.",
            "{category:?}"
        );
    }
}

#[test]
fn checked_blank_name_points_at_the_name() {
    let mut spec = playbook(&[], &[]);
    spec.name = " ".into();
    assert_eq!(refused(spec), invalid("/name"));
}

#[test]
fn checked_name_with_a_line_break_points_at_the_name() {
    let mut spec = playbook(&[], &[]);
    spec.name = "Blue\nteam".into();
    assert_eq!(refused(spec), invalid("/name"));
}

#[test]
fn checked_description_over_more_than_one_line_points_at_the_description() {
    let mut spec = playbook(&[], &[]);
    spec.description = "Reads things.\nAnd more.".into();
    assert_eq!(refused(spec), invalid("/description"));
}

/// A bidi override could show one name in a list while another is saved, and tag characters
/// show as nothing.
#[test]
fn checked_name_or_description_holding_a_bidi_override_isolate_or_tag_points_at_it() {
    for hidden in ["Wri\u{202e}ter", "Writer\u{2066}", "Writer\u{e0041}"] {
        let mut named = playbook(&[], &[]);
        named.name = hidden.into();
        assert_eq!(refused(named), invalid("/name"), "{hidden:?}");
        let mut described = playbook(&[], &[]);
        described.description = hidden.into();
        assert_eq!(refused(described), invalid("/description"), "{hidden:?}");
    }
}

#[test]
fn checked_blank_instructions_point_at_the_instructions() {
    let mut spec = playbook(&[], &[]);
    spec.instructions = "  ".into();
    assert_eq!(refused(spec), invalid("/instructions"));
}

#[test]
fn checked_unknown_tool_is_tool_not_found_at_its_place_in_the_tools() {
    let spec = playbook(&["time.now", "math.calculate", "files.delete"], &[]);
    assert_eq!(refused(spec), (ErrorCode::TOOL_NOT_FOUND, Some("/tools/2".to_owned())));
}

#[test]
fn checked_blank_tool_name_is_invalid_params_at_its_place_in_the_tools() {
    let why = check(playbook(&["time.now", "  "], &[])).unwrap_err();
    assert_eq!((why.code, why.field()), (ErrorCode::INVALID_PARAMS, Some("/tools/1")));
    assert_eq!(why.message, "Every tool the playbook offers needs a name.");
}

#[test]
fn checked_blank_preauthorized_tool_name_is_invalid_params_at_its_place() {
    let why = check(playbook(&["web.fetch"], &["web.fetch", ""])).unwrap_err();
    assert_eq!((why.code, why.field()), (ErrorCode::INVALID_PARAMS, Some("/preauthorized/1")));
    assert_eq!(why.message, "Every tool the playbook pre-authorizes needs a name.");
}

#[test]
fn checked_names_each_tool_the_way_clients_do_and_drops_repeats() {
    let spec = playbook(&["web_fetch", "time.now", "web.fetch"], &["web_fetch"]);
    let saved = check(spec).unwrap();
    assert_eq!(
        (saved.tools, saved.preauthorized),
        (vec!["web.fetch".to_owned(), "time.now".to_owned()], vec!["web.fetch".to_owned()])
    );
}

#[test]
fn checked_unknown_preauthorized_tool_is_tool_not_found_at_its_place() {
    let spec = playbook(&["web.fetch"], &["web.fetch", "files.delete"]);
    assert_eq!(refused(spec), (ErrorCode::TOOL_NOT_FOUND, Some("/preauthorized/1".to_owned())));
}

#[test]
fn checked_preauthorized_tool_the_playbook_does_not_offer_points_at_it() {
    let spec = playbook(&["time.now"], &["web.fetch"]);
    assert_eq!(refused(spec), invalid("/preauthorized/0"));
}

#[test]
fn checked_preauthorizing_a_tool_that_runs_at_g3_is_refused() {
    let raised = HashMap::from([("web.fetch".to_owned(), Grade::G3)]);
    let spec = playbook(&["web.fetch"], &["web.fetch"]);
    let why = checked(spec, &Registry::default(), &raised, &[]).unwrap_err();
    assert_eq!((why.code, why.field()), (ErrorCode::INVALID_PARAMS, Some("/preauthorized/0")));
    assert_eq!(
        why.message,
        "web.fetch runs at G3, and a playbook can't pre-authorize a tool at G3."
    );
}

/// The tool was raised to G3 after the playbook pre-authorized it. Saving the playbook again
/// keeps the flag, which no call at G3 honors, so lowering the grade brings it back.
#[test]
fn checked_preauthorization_the_playbook_already_held_of_a_tool_now_at_g3_is_kept() {
    let raised = HashMap::from([("web.fetch".to_owned(), Grade::G3)]);
    let spec = playbook(&["web.fetch"], &["web_fetch"]);
    let kept = ["web.fetch".to_owned()];
    let saved = checked(spec, &Registry::default(), &raised, &kept).unwrap();
    assert_eq!(saved.spec.preauthorized, ["web.fetch"]);
}

#[test]
fn checked_preauthorizing_a_g2_tool_it_offers_is_kept() {
    let saved = check(playbook(&["web.fetch"], &["web.fetch"])).unwrap();
    assert_eq!(saved.preauthorized, ["web.fetch"]);
}
