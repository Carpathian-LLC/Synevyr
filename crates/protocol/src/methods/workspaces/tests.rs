use serde_json::json;

use super::{
    CreateWorkspaceParams, MakeWorkspacePathParams, MoveWorkspacePathParams, RenameWorkspaceParams,
    SaveWorkspaceFileParams, WORKSPACE_CLEAR, WORKSPACE_CREATE, WORKSPACE_DELETE, WORKSPACE_FILES,
    WORKSPACE_LIST, WORKSPACE_MAKE, WORKSPACE_MOVE, WORKSPACE_READ, WORKSPACE_REMOVE,
    WORKSPACE_RENAME, WORKSPACE_SAVE, WorkspaceFile, WorkspaceFileParams, WorkspaceFilesResult,
    WorkspaceInfo, WorkspaceParams, WorkspacePath, WorkspaceText,
};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::CATALOG;

#[test]
fn create_workspace_params_description_is_optional() {
    let params: CreateWorkspaceParams = decode(WORKSPACE_CREATE, json!({"name": "Site"})).unwrap();
    assert_eq!(params, CreateWorkspaceParams { name: "Site".into(), description: String::new() });
    let missing = decode::<CreateWorkspaceParams>(WORKSPACE_CREATE, json!({"description": "x"}));
    assert!(missing.unwrap_err().to_string().contains("name"));
}

#[test]
fn rename_workspace_params_need_the_workspace_and_the_name() {
    let params: RenameWorkspaceParams =
        decode(WORKSPACE_RENAME, json!({"workspace": 3, "name": "Shop"})).unwrap();
    assert_eq!(params, RenameWorkspaceParams { workspace: 3, name: "Shop".into() });
    let missing = decode::<RenameWorkspaceParams>(WORKSPACE_RENAME, json!({"name": "Shop"}));
    assert!(missing.unwrap_err().to_string().contains("workspace"));
}

#[test]
fn workspace_params_need_the_workspace_id() {
    let params: WorkspaceParams = decode(WORKSPACE_CLEAR, json!({"workspace": 2})).unwrap();
    assert_eq!(params, WorkspaceParams { workspace: 2 });
    assert_eq!(serde_json::to_value(params).unwrap(), json!({"workspace": 2}));
    assert!(decode::<WorkspaceParams>(WORKSPACE_FILES, json!({})).is_err());
}

#[test]
fn workspace_file_params_need_the_workspace_and_a_path() {
    let params: WorkspaceFileParams =
        decode(WORKSPACE_READ, json!({"workspace": 1, "path": "notes/a.md"})).unwrap();
    assert_eq!(params, WorkspaceFileParams { workspace: 1, path: "notes/a.md".into() });
    let missing = decode::<WorkspaceFileParams>(WORKSPACE_DELETE, json!({"workspace": 1}));
    assert!(missing.unwrap_err().to_string().contains("path"));
}

#[test]
fn workspace_info_writes_every_field() {
    let info = WorkspaceInfo {
        id: 4,
        name: "Site".into(),
        description: "The shop's website.".into(),
        folder: "/home/sam/.synevyr/workspaces/4".into(),
        files: 2,
        bytes: 30,
        more: false,
        skills_off: Vec::new(),
    };
    let value = serde_json::to_value(&info).unwrap();
    let expected = json!({
        "id": 4, "name": "Site", "description": "The shop's website.",
        "folder": "/home/sam/.synevyr/workspaces/4", "files": 2, "bytes": 30, "more": false
    });
    assert_eq!(value, expected);
    assert_eq!(serde_json::from_value::<WorkspaceInfo>(value).unwrap(), info);
}

/// A workspace with skills off names them, and one from a daemon before 2.11 has none.
#[test]
fn workspace_info_names_its_skills_off_only_when_it_has_some() {
    let wire = json!({
        "id": 4, "name": "Site", "description": "", "folder": "/w/4", "files": 0, "bytes": 0,
        "more": false
    });
    let mut info: WorkspaceInfo = serde_json::from_value(wire).unwrap();
    assert!(info.skills_off.is_empty());
    info.skills_off = vec!["Plain language".into()];
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["skills_off"], json!(["Plain language"]));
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
fn save_workspace_file_params_need_the_path_and_the_text() {
    let value = json!({"workspace": 1, "path": "notes/a.md", "text": "# Notes\n"});
    let params: SaveWorkspaceFileParams = decode(WORKSPACE_SAVE, value).unwrap();
    let path = "notes/a.md".into();
    assert_eq!(params, SaveWorkspaceFileParams { workspace: 1, path, text: "# Notes\n".into() });
    let missing =
        decode::<SaveWorkspaceFileParams>(WORKSPACE_SAVE, json!({"workspace": 1, "path": "a"}));
    assert!(missing.unwrap_err().to_string().contains("text"));
}

#[test]
fn make_workspace_path_params_make_a_file_unless_told_folder() {
    let file: MakeWorkspacePathParams =
        decode(WORKSPACE_MAKE, json!({"workspace": 1, "path": "a.md"})).unwrap();
    assert!(!file.folder);
    let folder: MakeWorkspacePathParams =
        decode(WORKSPACE_MAKE, json!({"workspace": 1, "path": "drafts", "folder": true})).unwrap();
    assert_eq!(
        folder,
        MakeWorkspacePathParams { workspace: 1, path: "drafts".into(), folder: true }
    );
}

#[test]
fn move_workspace_path_params_need_where_it_goes() {
    let value = json!({"workspace": 2, "path": "a.md", "to": "old/a.md"});
    let params: MoveWorkspacePathParams = decode(WORKSPACE_MOVE, value).unwrap();
    assert_eq!(
        params,
        MoveWorkspacePathParams { workspace: 2, path: "a.md".into(), to: "old/a.md".into() }
    );
    let missing =
        decode::<MoveWorkspacePathParams>(WORKSPACE_MOVE, json!({"workspace": 2, "path": "a"}));
    assert!(missing.unwrap_err().to_string().contains("to"));
    let path = WorkspacePath { path: "old/a.md".into() };
    assert_eq!(serde_json::to_value(path).unwrap(), json!({"path": "old/a.md"}));
}

#[test]
fn workspace_files_result_lists_folders_and_reads_a_result_without_them() {
    let listing =
        WorkspaceFilesResult { files: vec![], folders: vec!["drafts".into()], truncated: false };
    let value = serde_json::to_value(&listing).unwrap();
    assert_eq!(value, json!({"files": [], "folders": ["drafts"], "truncated": false}));
    let older: WorkspaceFilesResult =
        serde_json::from_value(json!({"files": [], "truncated": true})).unwrap();
    assert_eq!(older.folders, Vec::<String>::new());
}

#[test]
fn catalog_lists_the_workspace_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    for method in [
        WORKSPACE_RENAME,
        WORKSPACE_REMOVE,
        WORKSPACE_FILES,
        WORKSPACE_READ,
        WORKSPACE_SAVE,
        WORKSPACE_MAKE,
        WORKSPACE_MOVE,
        WORKSPACE_DELETE,
        WORKSPACE_CLEAR,
    ] {
        assert!(errors(method).contains(&ErrorCode::WORKSPACE_NOT_FOUND), "{method}");
    }
    for method in [WORKSPACE_CREATE, WORKSPACE_RENAME] {
        assert!(errors(method).contains(&ErrorCode::WORKSPACE_EXISTS), "{method}");
        assert!(errors(method).contains(&ErrorCode::INVALID_PARAMS), "{method}");
    }
    for method in [WORKSPACE_READ, WORKSPACE_MOVE, WORKSPACE_DELETE] {
        assert!(errors(method).contains(&ErrorCode::WORKSPACE_FILE_NOT_FOUND), "{method}");
        assert!(errors(method).contains(&ErrorCode::INVALID_PARAMS), "{method}");
    }
    for method in [WORKSPACE_SAVE, WORKSPACE_MAKE] {
        assert!(errors(method).contains(&ErrorCode::INVALID_PARAMS), "{method}");
    }
    assert_eq!(errors(WORKSPACE_LIST), [ErrorCode::NOT_NEGOTIATED]);
}
