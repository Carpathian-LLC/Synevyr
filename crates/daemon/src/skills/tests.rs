use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::SkillSpec;

use super::{checked, included, not_included};

fn skill() -> SkillSpec {
    SkillSpec {
        name: "Log reading".into(),
        description: "Reads auth logs".into(),
        category: "Defense".into(),
        text: "Read the newest lines first.".into(),
    }
}

/// The pointer the error from checking `spec` carries, when it's `INVALID_PARAMS`.
fn refused_field(spec: &SkillSpec) -> Option<String> {
    let why = checked(spec).unwrap_err();
    assert_eq!(why.code, ErrorCode::INVALID_PARAMS);
    why.field().map(str::to_owned)
}

#[test]
fn checked_trims_the_name_description_and_text() {
    let spec = SkillSpec {
        name: "  Log reading ".into(),
        description: " Reads auth logs ".into(),
        category: " Defense ".into(),
        text: "\n Read the newest lines first. \n".into(),
    };
    assert_eq!(checked(&spec).unwrap(), skill());
}

#[test]
fn checked_blank_category_leaves_the_skill_uncategorized() {
    let spec = SkillSpec { category: " ".into(), ..skill() };
    assert_eq!(checked(&spec).unwrap().category, "");
}

#[test]
fn checked_category_over_more_than_one_line_points_at_the_category() {
    let spec = SkillSpec { category: "Defense\nand more".into(), ..skill() };
    assert_eq!(refused_field(&spec).as_deref(), Some("/category"));
}

#[test]
fn checked_blank_name_points_at_the_name() {
    let spec = SkillSpec { name: " ".into(), ..skill() };
    assert_eq!(refused_field(&spec).as_deref(), Some("/name"));
}

#[test]
fn checked_description_over_more_than_one_line_points_at_the_description() {
    let spec = SkillSpec { description: "Reads logs.\nAnd more.".into(), ..skill() };
    assert_eq!(refused_field(&spec).as_deref(), Some("/description"));
}

#[test]
fn checked_blank_text_points_at_the_text() {
    let spec = SkillSpec { text: " \n ".into(), ..skill() };
    assert_eq!(refused_field(&spec).as_deref(), Some("/text"));
}

#[test]
fn included_trims_each_name_and_drops_repeats_in_the_order_first_listed() {
    let names = [" Source checking ".into(), "Plain language".into(), "Source checking".into()];
    assert_eq!(included(&names).unwrap(), ["Source checking", "Plain language"]);
}

#[test]
fn included_blank_name_is_invalid_params_at_its_place_saying_it_needs_a_name() {
    let names = ["Plain language".into(), " ".into(), String::new()];
    let why = included(&names).unwrap_err();
    assert_eq!(why.code, ErrorCode::INVALID_PARAMS);
    assert_eq!(why.field(), Some("/skills/1"));
    assert_eq!(why.message, "Every skill the playbook includes needs a name.");
}

/// The store sees each skill once, so the pointer comes from the skills the client listed.
#[test]
fn not_included_is_skill_not_found_at_the_first_place_the_request_lists_it() {
    let names =
        ["Plain language".into(), "Plain language".into(), " Poetry ".into(), "Poetry".into()];
    let why = not_included(&names, "Poetry");
    assert_eq!(why.code, ErrorCode::SKILL_NOT_FOUND);
    assert_eq!(why.field(), Some("/skills/2"));
}
