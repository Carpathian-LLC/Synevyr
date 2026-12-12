use serde_json::json;

use super::{
    MadeIn, SKILL_REMOVE, SKILL_SAVE, SKILL_SWITCH, SaveSkillParams, SkillInfo, SkillSpec,
    SwitchSkillParams,
};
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
    let wire = json!({"name": "Scope check", "category": "Defense", "text": "Ask."});
    let skill: SkillSpec = decode(SKILL_SAVE, wire).unwrap();
    let info = SkillInfo { skill, updated_at: 10, made_in: None, carpathian_level: None };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["category"], json!("Defense"));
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
    let info = SkillInfo { skill, updated_at: 10, made_in: None, carpathian_level: None };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!((value["name"].clone(), value["updated_at"].clone()), (json!("Triage"), json!(10)));
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), info);
}

#[test]
fn skill_info_made_by_a_model_in_a_run_or_a_chat_says_where_on_the_wire() {
    let skill: SkillSpec = decode(SKILL_SAVE, json!({"name": "Triage"})).unwrap();
    let run = Some(MadeIn::Run(12));
    let in_run =
        SkillInfo { skill: skill.clone(), updated_at: 10, made_in: run, carpathian_level: None };
    let value = serde_json::to_value(&in_run).unwrap();
    assert_eq!(value["made_in"], json!({"run": 12}));
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), in_run);
    let chat = Some(MadeIn::Chat(Some("c-7".into())));
    let in_chat = SkillInfo { skill, updated_at: 10, made_in: chat, carpathian_level: None };
    let value = serde_json::to_value(&in_chat).unwrap();
    assert_eq!(value["made_in"], json!({"chat": "c-7"}));
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), in_chat);
}

/// A skill a person saved, and one from a daemon before models made skills, has no `made_in`.
#[test]
fn skill_info_a_person_saved_leaves_made_in_off_the_wire() {
    let skill: SkillSpec = decode(SKILL_SAVE, json!({"name": "Triage"})).unwrap();
    let own = SkillInfo { skill, updated_at: 10, made_in: None, carpathian_level: None };
    let value = serde_json::to_value(own).unwrap();
    assert!(value.get("made_in").is_none(), "{value}");
    let read: SkillInfo = serde_json::from_value(value).unwrap();
    assert_eq!(read.made_in, None);
}

#[test]
fn skill_info_from_carpathian_names_its_level_on_the_wire_and_one_saved_here_leaves_it_off() {
    let skill: SkillSpec = decode(SKILL_SAVE, json!({"name": "Triage"})).unwrap();
    let carpathian_level = Some("defense".to_owned());
    let sent = SkillInfo { skill: skill.clone(), updated_at: 10, made_in: None, carpathian_level };
    let value = serde_json::to_value(&sent).unwrap();
    assert_eq!(value["carpathian_level"], json!("defense"));
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), sent);
    let own = SkillInfo { skill, updated_at: 10, made_in: None, carpathian_level: None };
    let value = serde_json::to_value(&own).unwrap();
    assert!(value.get("carpathian_level").is_none(), "{value}");
    assert_eq!(serde_json::from_value::<SkillInfo>(value).unwrap(), own);
}

#[test]
fn catalog_lists_the_skill_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    assert!(errors(SKILL_SAVE).contains(&ErrorCode::SKILL_EXISTS));
    assert!(errors(SKILL_REMOVE).contains(&ErrorCode::SKILL_NOT_FOUND));
    assert!(!errors(SKILL_REMOVE).contains(&ErrorCode::SKILL_IN_USE));
    assert!(errors(super::super::PLAYBOOK_SAVE).contains(&ErrorCode::SKILL_NOT_FOUND));
}

/// Something Carpathian sent can't be changed or deleted, and a hidden one answers as unknown.
#[test]
fn catalog_lists_read_only_and_not_found_for_every_save_and_remove() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    let playbook_save = super::super::PLAYBOOK_SAVE;
    let playbook_remove = super::super::PLAYBOOK_REMOVE;
    for method in [SKILL_SAVE, SKILL_REMOVE, playbook_save, playbook_remove] {
        assert!(errors(method).contains(&ErrorCode::READ_ONLY), "{method}");
        assert!(errors(method).contains(&ErrorCode::CARPATHIAN_UNREACHABLE), "{method}");
    }
    assert!(errors(SKILL_SAVE).contains(&ErrorCode::SKILL_NOT_FOUND));
    assert!(errors(playbook_save).contains(&ErrorCode::PLAYBOOK_NOT_FOUND));
}

#[test]
fn switch_skill_params_need_the_name_the_workspace_and_on() {
    let wire = json!({"name": "Plain language", "workspace": 3, "on": false});
    let params: SwitchSkillParams = decode(SKILL_SWITCH, wire).unwrap();
    let expected = SwitchSkillParams { name: "Plain language".into(), workspace: 3, on: false };
    assert_eq!(params, expected);
    let missing = decode::<SwitchSkillParams>(SKILL_SWITCH, json!({"name": "A", "workspace": 3}));
    assert!(missing.unwrap_err().to_string().contains("on"));
}

#[test]
fn skill_switch_is_in_the_catalog_with_its_errors() {
    let spec = CATALOG.iter().find(|spec| spec.name == SKILL_SWITCH).unwrap();
    for code in [ErrorCode::SKILL_NOT_FOUND, ErrorCode::WORKSPACE_NOT_FOUND] {
        assert!(spec.errors.contains(&code), "{code:?}");
    }
}
