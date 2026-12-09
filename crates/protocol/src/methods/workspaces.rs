//! Workspaces: the folders where models write files and run code. Each playbook has its own,
//! and answers given without a playbook share the general one. A person sees what's in each,
//! reads a file, deletes one, or clears a workspace out.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Lists every workspace: the general one first, then each playbook's.
pub const WORKSPACE_LIST: &str = "workspace.list";
/// Lists the files in one workspace.
pub const WORKSPACE_FILES: &str = "workspace.files";
/// Reads one file in a workspace.
pub const WORKSPACE_READ: &str = "workspace.read";
/// Deletes one file from a workspace.
pub const WORKSPACE_DELETE: &str = "workspace.delete";
/// Deletes every file in a workspace.
pub const WORKSPACE_CLEAR: &str = "workspace.clear";

/// The most bytes of a file's text `workspace.read` hands back: a long script or report
/// whole, while a file a program filled can't swamp the window that shows it.
pub const MAX_SHOWN_BYTES: usize = 256 * 1024;

/// A workspace and how much it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    /// The playbook it belongs to, or `None` for the general workspace.
    pub playbook: Option<String>,
    /// Its folder on this machine.
    pub folder: String,
    /// How many files it holds.
    pub files: u64,
    /// How many bytes they hold together.
    pub bytes: u64,
    /// Whether the count stopped early, so it holds more than this.
    pub more: bool,
}

/// Result of `workspace.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacesResult {
    /// The general workspace first, then each playbook's by name.
    pub workspaces: Vec<WorkspaceInfo>,
}

/// Names one workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceParams {
    /// The playbook whose workspace it is. Left out, the general workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
}

/// Names one file in a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceFileParams {
    /// The playbook whose workspace it is. Left out, the general workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
    /// The file's path inside the workspace, with `/` between folders.
    pub path: String,
}

/// A file in a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceFile {
    /// Its path inside the workspace, with `/` between folders.
    pub path: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// When it last changed, in seconds since the Unix epoch.
    pub modified_at: u64,
}

/// Result of `workspace.files`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceFilesResult {
    /// The files, sorted by path.
    pub files: Vec<WorkspaceFile>,
    /// Whether some files were left out, past the most the daemon lists or past the most
    /// entries it reads.
    pub truncated: bool,
}

/// Result of `workspace.read`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceText {
    /// The file's path, with the names it has on disk.
    pub path: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its text, or `None` when it isn't UTF-8 text, such as an image.
    pub text: Option<String>,
    /// Whether the text stops before the file ends.
    pub truncated: bool,
}

/// The errors a method naming one file can return.
const FILE_ERRORS: &[ErrorCode] = &[
    ErrorCode::NOT_NEGOTIATED,
    ErrorCode::INVALID_PARAMS,
    ErrorCode::PLAYBOOK_NOT_FOUND,
    ErrorCode::WORKSPACE_FILE_NOT_FOUND,
];

pub(super) const LIST: MethodSpec = MethodSpec {
    name: WORKSPACE_LIST,
    direction: Direction::Request,
    summary: "Lists every workspace, the general one first, with its folder and how much it \
              holds.",
    params: "none",
    result: "WorkspacesResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const FILES: MethodSpec = MethodSpec {
    name: WORKSPACE_FILES,
    direction: Direction::Request,
    summary: "Lists the files in the general workspace or a playbook's, with each one's size \
              and when it changed.",
    params: "WorkspaceParams",
    result: "WorkspaceFilesResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PLAYBOOK_NOT_FOUND],
};

pub(super) const READ: MethodSpec = MethodSpec {
    name: WORKSPACE_READ,
    direction: Direction::Request,
    summary: "Reads a file in a workspace, its text cut short past 256 KiB.",
    params: "WorkspaceFileParams",
    result: "WorkspaceText",
    errors: FILE_ERRORS,
};

pub(super) const DELETE: MethodSpec = MethodSpec {
    name: WORKSPACE_DELETE,
    direction: Direction::Request,
    summary: "Deletes a file from a workspace, along with any folder it leaves empty.",
    params: "WorkspaceFileParams",
    result: "none",
    errors: FILE_ERRORS,
};

pub(super) const CLEAR: MethodSpec = MethodSpec {
    name: WORKSPACE_CLEAR,
    direction: Direction::Request,
    summary: "Deletes every file and folder in a workspace.",
    params: "WorkspaceParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PLAYBOOK_NOT_FOUND],
};
