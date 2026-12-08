use serde_json::json;

use super::{
    KeepMemoryParams, ListMemoriesParams, MEMORY_KEEP, MEMORY_LIST, MEMORY_REMOVE, MEMORY_WRITE,
    MemoryInfo, MemoryState,
};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::CATALOG;

#[test]
fn memory_state_is_written_in_lowercase() {
    let states = [MemoryState::Suggested, MemoryState::Kept];
    let written: Vec<String> =
        states.iter().map(|state| serde_json::to_value(state).unwrap().to_string()).collect();
    assert_eq!(written, ["\"suggested\"", "\"kept\""]);
}

#[test]
fn list_memories_params_are_each_optional_and_left_off_the_wire_when_absent() {
    let params: ListMemoriesParams = decode(MEMORY_LIST, json!({})).unwrap();
    assert_eq!(params, ListMemoriesParams::default());
    assert_eq!(serde_json::to_value(&params).unwrap(), json!({}));
    let kept: ListMemoriesParams =
        decode(MEMORY_LIST, json!({"playbook": "Blue team", "state": "kept"})).unwrap();
    assert_eq!(
        (kept.playbook.as_deref(), kept.state),
        (Some("Blue team"), Some(MemoryState::Kept))
    );
}

#[test]
fn keep_memory_params_text_is_optional_and_left_off_the_wire_when_absent() {
    let params: KeepMemoryParams = decode(MEMORY_KEEP, json!({"id": 4})).unwrap();
    assert_eq!(params, KeepMemoryParams { id: 4, text: None });
    assert_eq!(serde_json::to_value(&params).unwrap(), json!({"id": 4}));
}

#[test]
fn memory_info_writes_every_field_with_its_state_in_lowercase() {
    let info = MemoryInfo {
        id: 3,
        playbook: "Blue team".into(),
        text: "The SIEM is Wazuh.".into(),
        state: MemoryState::Suggested,
        updated_at: 10,
    };
    let value = serde_json::to_value(&info).unwrap();
    let expected = json!({
        "id": 3, "playbook": "Blue team", "text": "The SIEM is Wazuh.", "state": "suggested",
        "updated_at": 10
    });
    assert_eq!(value, expected);
    assert_eq!(serde_json::from_value::<MemoryInfo>(value).unwrap(), info);
}

#[test]
fn catalog_lists_the_memory_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    assert!(errors(MEMORY_LIST).contains(&ErrorCode::PLAYBOOK_NOT_FOUND));
    assert!(errors(MEMORY_WRITE).contains(&ErrorCode::PLAYBOOK_NOT_FOUND));
    assert!(errors(MEMORY_KEEP).contains(&ErrorCode::MEMORY_NOT_FOUND));
    assert!(errors(MEMORY_REMOVE).contains(&ErrorCode::MEMORY_NOT_FOUND));
}
