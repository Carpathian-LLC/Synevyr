use serde_json::json;

use super::{
    WORKSPACE_CLEAR, WORKSPACE_DELETE, WORKSPACE_FILES, WORKSPACE_LIST, WORKSPACE_READ,
    WorkspaceFile, WorkspaceFileParams, WorkspaceInfo, WorkspaceParams, WorkspaceText,
};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::CATALOG;

#[test]
fn workspace_params_playbook_is_optional_and_left_off_the_wire_when_absent() {
    let general: WorkspaceParams = decode(WORKSPACE_FILES, json!({})).unwrap();
    assert_eq!(general, WorkspaceParams::default());
    assert_eq!(serde_json::to_value(&general).unwrap(), json!({}));
    let playbook: WorkspaceParams =
        decode(WORKSPACE_CLEAR, json!({"playbook": "Blue team"})).unwrap();
    assert_eq!(playbook.playbook.as_deref(), Some("Blue team"));
}

#[test]
fn workspace_file_params_need_a_path_and_take_an_optional_playbook() {
    let params: WorkspaceFileParams =
        decode(WORKSPACE_READ, json!({"path": "reports/notes.txt"})).unwrap();
    assert_eq!(params, WorkspaceFileParams { playbook: None, path: "reports/notes.txt".into() });
    assert_eq!(serde_json::to_value(&params).unwrap(), json!({"path": "reports/notes.txt"}));
    let missing = decode::<WorkspaceFileParams>(WORKSPACE_DELETE, json!({"playbook": "Blue"}));
    assert!(missing.unwrap_err().to_string().contains("path"));
}

#[test]
fn workspace_info_writes_the_general_workspace_with_a_null_playbook() {
    let info = WorkspaceInfo {
        playbook: None,
        folder: "/home/sam/.synevyr/workspaces/general".into(),
        files: 2,
        bytes: 30,
        more: false,
    };
    let value = serde_json::to_value(&info).unwrap();
    let expected = json!({
        "playbook": null, "folder": "/home/sam/.synevyr/workspaces/general", "files": 2,
        "bytes": 30, "more": false
    });
    assert_eq!(value, expected);
    assert_eq!(serde_json::from_value::<WorkspaceInfo>(value).unwrap(), info);
}

#[test]
fn workspace_file_and_text_write_every_field() {
    let file = WorkspaceFile { path: "a.py".into(), bytes: 12, modified_at: 40 };
    assert_eq!(
        serde_json::to_value(&file).unwrap(),
        json!({"path": "a.py", "bytes": 12, "modified_at": 40})
    );
    let image = WorkspaceText { path: "plot.png".into(), bytes: 900, text: None, truncated: false };
    assert_eq!(
        serde_json::to_value(&image).unwrap(),
        json!({"path": "plot.png", "bytes": 900, "text": null, "truncated": false})
    );
}

#[test]
fn catalog_lists_the_workspace_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    for method in [WORKSPACE_FILES, WORKSPACE_READ, WORKSPACE_DELETE, WORKSPACE_CLEAR] {
        assert!(errors(method).contains(&ErrorCode::PLAYBOOK_NOT_FOUND), "{method}");
    }
    for method in [WORKSPACE_READ, WORKSPACE_DELETE] {
        assert!(errors(method).contains(&ErrorCode::WORKSPACE_FILE_NOT_FOUND), "{method}");
        assert!(errors(method).contains(&ErrorCode::INVALID_PARAMS), "{method}");
    }
    assert_eq!(errors(WORKSPACE_LIST), [ErrorCode::NOT_NEGOTIATED]);
}
