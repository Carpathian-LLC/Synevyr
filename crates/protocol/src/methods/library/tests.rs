use serde_json::json;

use super::{CopyPlaybookParams, PLAYBOOK_COPY, PLAYBOOK_UPDATE, UpdatePlaybookParams};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::{CATALOG, PLAYBOOK_SAVE, PlaybookInfo, SavePlaybookParams};

#[test]
fn copy_playbook_params_name_the_copy_as() {
    let wire = json!({"name": "Writer", "workspace": 2, "as": "Blog writer"});
    let params: CopyPlaybookParams = decode(PLAYBOOK_COPY, wire.clone()).unwrap();
    let expected = CopyPlaybookParams {
        name: "Writer".into(),
        workspace: Some(2),
        copy: "Blog writer".into(),
    };
    assert_eq!(params, expected);
    assert_eq!(serde_json::to_value(&params).unwrap(), wire);
}

#[test]
fn copy_playbook_params_without_a_workspace_copy_into_the_playbook_library() {
    let params: CopyPlaybookParams =
        decode(PLAYBOOK_COPY, json!({"name": "Blog writer", "as": "Writer two"})).unwrap();
    assert_eq!(params.workspace, None);
}

#[test]
fn update_playbook_params_name_the_workspace_playbook() {
    let params: UpdatePlaybookParams =
        decode(PLAYBOOK_UPDATE, json!({"name": "Blog writer"})).unwrap();
    assert_eq!(params, UpdatePlaybookParams { name: "Blog writer".into() });
}

#[test]
fn save_playbook_params_workspace_is_optional_and_left_off_the_wire_when_absent() {
    let wire = json!({"name": "Notes", "instructions": "Write."});
    let params: SavePlaybookParams = decode(PLAYBOOK_SAVE, wire).unwrap();
    assert_eq!(params.workspace, None);
    assert_eq!(serde_json::to_value(&params).unwrap().get("workspace"), None);
    let placed = SavePlaybookParams { workspace: Some(4), ..params };
    let value = serde_json::to_value(&placed).unwrap();
    assert_eq!(value["workspace"], json!(4));
    assert_eq!(serde_json::from_value::<SavePlaybookParams>(value).unwrap(), placed);
}

#[test]
fn playbook_info_from_an_older_daemon_reads_as_a_playbook_library_playbook_that_is_current() {
    let wire = json!({"name": "Notes", "instructions": "Write.", "updated_at": 10});
    let info: PlaybookInfo = serde_json::from_value(wire).unwrap();
    assert_eq!((info.workspace, info.copied_from.as_deref(), info.behind), (None, None, false));
}

#[test]
fn playbook_info_writes_a_playbook_library_playbooks_workspace_as_null() {
    let wire = json!({"name": "Notes", "instructions": "Write.", "updated_at": 10});
    let info: PlaybookInfo = serde_json::from_value(wire).unwrap();
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!((value["workspace"].clone(), value["behind"].clone()), (json!(null), json!(false)));
    assert_eq!(value.get("copied_from"), None);
    let copy = PlaybookInfo {
        workspace: Some(3),
        copied_from: Some("Writer".into()),
        behind: true,
        ..info
    };
    let value = serde_json::to_value(&copy).unwrap();
    assert_eq!(value["copied_from"], json!("Writer"));
    assert_eq!(serde_json::from_value::<PlaybookInfo>(value).unwrap(), copy);
}

#[test]
fn catalog_lists_the_playbook_library_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    assert!(errors(PLAYBOOK_COPY).contains(&ErrorCode::PLAYBOOK_EXISTS));
    assert!(errors(PLAYBOOK_COPY).contains(&ErrorCode::WORKSPACE_NOT_FOUND));
    assert!(errors(PLAYBOOK_UPDATE).contains(&ErrorCode::PLAYBOOK_NOT_FOUND));
    assert!(errors(PLAYBOOK_SAVE).contains(&ErrorCode::WORKSPACE_NOT_FOUND));
}
