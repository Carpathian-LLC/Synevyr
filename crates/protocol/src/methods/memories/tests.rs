use serde_json::json;

use super::{
    KeepMemoryParams, ListMemoriesParams, MEMORY_KEEP, MEMORY_LIST, MEMORY_PROMOTE, MEMORY_REMOVE,
    MEMORY_WRITE, MemoryInfo, MemoryState, PromoteMemoryParams, WriteMemoryParams,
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
        decode(MEMORY_LIST, json!({"workspace": 2, "platform": true, "state": "kept"})).unwrap();
    assert_eq!(
        (kept.workspace, kept.platform, kept.state),
        (Some(2), true, Some(MemoryState::Kept))
    );
}

#[test]
fn keep_memory_params_text_is_optional_and_left_off_the_wire_when_absent() {
    let params: KeepMemoryParams = decode(MEMORY_KEEP, json!({"id": 4})).unwrap();
    assert_eq!(params, KeepMemoryParams { id: 4, text: None });
    assert_eq!(serde_json::to_value(&params).unwrap(), json!({"id": 4}));
}

#[test]
fn write_memory_params_without_a_workspace_write_a_platform_memory() {
    let params: WriteMemoryParams = decode(MEMORY_WRITE, json!({"text": "Wazuh."})).unwrap();
    assert_eq!(params, WriteMemoryParams { workspace: None, text: "Wazuh.".into() });
    let project: WriteMemoryParams =
        decode(MEMORY_WRITE, json!({"workspace": 3, "text": "Wazuh."})).unwrap();
    assert_eq!(project.workspace, Some(3));
}

#[test]
fn promote_memory_params_name_the_memory() {
    let params: PromoteMemoryParams = decode(MEMORY_PROMOTE, json!({"id": 7})).unwrap();
    assert_eq!(params, PromoteMemoryParams { id: 7 });
}

#[test]
fn memory_info_writes_every_field_with_a_platform_memorys_workspace_as_null() {
    let info = MemoryInfo {
        id: 3,
        workspace: None,
        text: "The SIEM is Wazuh.".into(),
        state: MemoryState::Suggested,
        updated_at: 10,
    };
    let value = serde_json::to_value(&info).unwrap();
    let expected = json!({
        "id": 3, "workspace": null, "text": "The SIEM is Wazuh.", "state": "suggested",
        "updated_at": 10
    });
    assert_eq!(value, expected);
    assert_eq!(serde_json::from_value::<MemoryInfo>(value).unwrap(), info);
}

#[test]
fn catalog_lists_the_memory_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    assert!(errors(MEMORY_LIST).contains(&ErrorCode::WORKSPACE_NOT_FOUND));
    assert!(errors(MEMORY_WRITE).contains(&ErrorCode::WORKSPACE_NOT_FOUND));
    assert!(errors(MEMORY_KEEP).contains(&ErrorCode::MEMORY_NOT_FOUND));
    assert!(errors(MEMORY_PROMOTE).contains(&ErrorCode::MEMORY_NOT_FOUND));
    assert!(errors(MEMORY_REMOVE).contains(&ErrorCode::MEMORY_NOT_FOUND));
}
