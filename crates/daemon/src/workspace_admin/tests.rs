use synevyr_protocol::ErrorCode;
use synevyr_sandbox::SandboxError;

use super::refused;
use crate::workspaces::WorkspaceError;

#[test]
fn refused_of_a_missing_file_is_not_found_at_the_path_naming_it() {
    let error = refused(WorkspaceError::Sandbox(SandboxError::NotFound("a/b.txt".into())));
    assert_eq!((error.code, error.field()), (ErrorCode::WORKSPACE_FILE_NOT_FOUND, Some("/path")));
    assert!(error.message.contains("a/b.txt"), "{}", error.message);
}

#[test]
fn refused_of_a_path_the_rules_refuse_is_invalid_at_the_path_with_the_reason() {
    let error = refused(WorkspaceError::Sandbox(SandboxError::Refused("Not that.".into())));
    assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, Some("/path")));
    assert_eq!(error.message, "Not that.");
}

#[test]
fn refused_of_any_other_failure_is_the_daemons_own() {
    let error = refused(WorkspaceError::Worker("stopped".into()));
    assert_eq!((error.code, error.field()), (ErrorCode::INTERNAL, None));
}
