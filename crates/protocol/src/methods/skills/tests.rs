use serde_json::json;

use super::{SKILL_REMOVE, SKILL_SAVE, SaveSkillParams, SkillInfo, SkillSpec};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::CATALOG;

#[test]
fn skill_spec_description_and_text_are_optional_on_the_wire() {
    let spec: SkillSpec = decode(SKILL_SAVE, json!({"name": "Phishing triage"})).unwrap();
    assert_eq!((spec.description.as_str(), spec.text.as_str()), ("", ""));
}

/// A client from before categories sends none, and the skill is saved uncategorized.
#[test]
fn skill_spec_category_is_optional_on_the_wire_and_empty_when_left_out() {
    let spec: SkillSpec = decode(SKILL_SAVE, json!({"name": "Phishing triage"})).unwrap();
    assert_eq!(spec.category, "");
}

#[test]
fn skill_info_carries_the_category_at_the_top_level() {
    let wire = json!({"name": "Scope check", "category": "Reconnaissance", "text": "Ask."});
    let skill: SkillSpec = decode(SKILL_SAVE, wire).unwrap();
    let info = SkillInfo { skill, updated_at: 10 };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["category"], json!("Reconnaissance"));
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), info);
}

#[test]
fn save_skill_params_carry_replaces_beside_the_skill_fields() {
    let skill: SkillSpec = decode(SKILL_SAVE, json!({"name": "Triage", "text": "Read."})).unwrap();
    let params = SaveSkillParams { skill, replaces: Some("Phishing triage".into()) };
    let value = serde_json::to_value(&params).unwrap();
    assert_eq!(
        (value["name"].clone(), value["text"].clone(), value["replaces"].clone()),
        (json!("Triage"), json!("Read."), json!("Phishing triage"))
    );
    assert_eq!(serde_json::from_value::<SaveSkillParams>(value).unwrap(), params);
}

#[test]
fn save_skill_params_without_replaces_leave_it_off_the_wire() {
    let skill: SkillSpec = decode(SKILL_SAVE, json!({"name": "Triage"})).unwrap();
    let value = serde_json::to_value(SaveSkillParams { skill, replaces: None }).unwrap();
    assert!(value.get("replaces").is_none(), "{value}");
}

#[test]
fn skill_info_carries_the_skill_fields_at_the_top_level() {
    let skill: SkillSpec = decode(SKILL_SAVE, json!({"name": "Triage", "text": "Read."})).unwrap();
    let info = SkillInfo { skill, updated_at: 10 };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!((value["name"].clone(), value["updated_at"].clone()), (json!("Triage"), json!(10)));
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), info);
}

#[test]
fn catalog_lists_the_skill_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    assert!(errors(SKILL_SAVE).contains(&ErrorCode::SKILL_EXISTS));
    assert!(errors(SKILL_REMOVE).contains(&ErrorCode::SKILL_NOT_FOUND));
    assert!(errors(SKILL_REMOVE).contains(&ErrorCode::SKILL_IN_USE));
    assert!(errors(super::super::PLAYBOOK_SAVE).contains(&ErrorCode::SKILL_NOT_FOUND));
}
