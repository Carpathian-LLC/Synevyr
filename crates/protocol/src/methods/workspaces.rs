//! Workspaces: the projects a person makes, each a folder laid out like a small repository
//! where models write files and run code. A chat or run works in the one it names. A person
//! makes, renames and removes them, sees what's in each, reads, saves, makes, moves and
//! deletes files and folders, or clears a workspace out.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Makes a workspace and its folder.
pub const WORKSPACE_CREATE: &str = "workspace.create";
/// Lists every workspace by name.
pub const WORKSPACE_LIST: &str = "workspace.list";
/// Gives a workspace a new name.
pub const WORKSPACE_RENAME: &str = "workspace.rename";
/// Removes a workspace and deletes its folder.
pub const WORKSPACE_REMOVE: &str = "workspace.remove";
/// Lists the files in one workspace.
pub const WORKSPACE_FILES: &str = "workspace.files";
/// Reads one file in a workspace.
pub const WORKSPACE_READ: &str = "workspace.read";
/// Saves text to one file in a workspace.
pub const WORKSPACE_SAVE: &str = "workspace.save";
/// Makes an empty file or folder in a workspace.
pub const WORKSPACE_MAKE: &str = "workspace.make";
/// Moves or renames a file or folder in a workspace.
pub const WORKSPACE_MOVE: &str = "workspace.move";
/// Deletes one file or folder from a workspace.
pub const WORKSPACE_DELETE: &str = "workspace.delete";
/// Deletes every file in a workspace.
pub const WORKSPACE_CLEAR: &str = "workspace.clear";

/// The most bytes of a file's text `workspace.read` hands back: a long script or report
/// whole, while a file a program filled can't swamp the window that shows it.
pub const MAX_SHOWN_BYTES: usize = 256 * 1024;

/// A workspace and how much it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    /// Its id, which chats and runs name it by.
    pub id: u64,
    /// Its name, unique among workspaces.
    pub name: String,
    /// What the person said it's for, or empty.
    pub description: String,
    /// Its folder on this machine.
    pub folder: String,
    /// How many files it holds.
    pub files: u64,
    /// How many bytes they hold together.
    pub bytes: u64,
    /// Whether the count stopped early, so it holds more than this.
    pub more: bool,
    /// The skills turned off in it with `skill.switch`, by name (protocol 2.11). Empty when
    /// none are, and from a daemon before 2.11.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills_off: Vec<String>,
}

/// Result of `workspace.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacesResult {
    /// Every workspace, sorted by name.
    pub workspaces: Vec<WorkspaceInfo>,
}

/// Params for `workspace.create`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateWorkspaceParams {
    /// Its name: 1 to 64 characters, unique among workspaces.
    pub name: String,
    /// What it's for, kept in its `README.md`. Left out, empty.
    #[serde(default)]
    pub description: String,
}

/// Params for `workspace.rename`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameWorkspaceParams {
    /// The workspace's id.
    pub workspace: u64,
    /// Its new name: 1 to 64 characters, unique among workspaces.
    pub name: String,
}

/// Names one workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceParams {
    /// The workspace's id.
    pub workspace: u64,
}

/// Names one file in a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceFileParams {
    /// The workspace's id.
    pub workspace: u64,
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
    /// The folders, empty ones too, sorted by path. Left out by a daemon older than protocol
    /// 2.4, so read as none.
    #[serde(default)]
    pub folders: Vec<String>,
    /// Whether some files or folders were left out, past the most the daemon lists or past the
    /// most entries it reads.
    pub truncated: bool,
}

/// Params for `workspace.save`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveWorkspaceFileParams {
    /// The workspace's id.
    pub workspace: u64,
    /// The file's path inside the workspace, with `/` between folders. A file that isn't there
    /// yet is made, with the folders above it.
    pub path: String,
    /// What the file holds after the save.
    pub text: String,
}

/// Params for `workspace.make`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MakeWorkspacePathParams {
    /// The workspace's id.
    pub workspace: u64,
    /// The new file's or folder's path inside the workspace, with `/` between folders.
    pub path: String,
    /// Whether to make a folder. Left out, an empty file is made.
    #[serde(default)]
    pub folder: bool,
}

/// Params for `workspace.move`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveWorkspacePathParams {
    /// The workspace's id.
    pub workspace: u64,
    /// The path of the file or folder to move.
    pub path: String,
    /// Its new path, where nothing else may be. Changing only the case renames it.
    pub to: String,
}

/// Result of `workspace.save`, `workspace.make` and `workspace.move`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacePath {
    /// The path it's at now, with the names the folders above it have on disk.
    pub path: String,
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
    ErrorCode::WORKSPACE_NOT_FOUND,
    ErrorCode::WORKSPACE_FILE_NOT_FOUND,
];

/// The errors a method adding a file or folder can return.
const ADD_ERRORS: &[ErrorCode] =
    &[ErrorCode::NOT_NEGOTIATED, ErrorCode::INVALID_PARAMS, ErrorCode::WORKSPACE_NOT_FOUND];

/// The errors a method naming one workspace can return.
const WORKSPACE_ERRORS: &[ErrorCode] = &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKSPACE_NOT_FOUND];

pub(super) const CREATE: MethodSpec = MethodSpec {
    name: WORKSPACE_CREATE,
    direction: Direction::Request,
    summary: "Makes a workspace and its folder, with a README.md holding its name and \
              description and empty files and notes folders.",
    params: "CreateWorkspaceParams",
    result: "WorkspaceInfo",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::INVALID_PARAMS, ErrorCode::WORKSPACE_EXISTS],
};

pub(super) const LIST: MethodSpec = MethodSpec {
    name: WORKSPACE_LIST,
    direction: Direction::Request,
    summary: "Lists every workspace by name, with its folder and how much it holds.",
    params: "none",
    result: "WorkspacesResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const RENAME: MethodSpec = MethodSpec {
    name: WORKSPACE_RENAME,
    direction: Direction::Request,
    summary: "Gives a workspace a new name, and its README.md the new heading.",
    params: "RenameWorkspaceParams",
    result: "none",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::WORKSPACE_EXISTS,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: WORKSPACE_REMOVE,
    direction: Direction::Request,
    summary: "Removes a workspace and deletes its folder with every file in it.",
    params: "WorkspaceParams",
    result: "none",
    errors: WORKSPACE_ERRORS,
};

pub(super) const FILES: MethodSpec = MethodSpec {
    name: WORKSPACE_FILES,
    direction: Direction::Request,
    summary: "Lists the files in a workspace, with each one's size and when it changed, and \
              its folders, empty ones too.",
    params: "WorkspaceParams",
    result: "WorkspaceFilesResult",
    errors: WORKSPACE_ERRORS,
};

pub(super) const READ: MethodSpec = MethodSpec {
    name: WORKSPACE_READ,
    direction: Direction::Request,
    summary: "Reads a file in a workspace, its text cut short past 256 KiB.",
    params: "WorkspaceFileParams",
    result: "WorkspaceText",
    errors: FILE_ERRORS,
};

pub(super) const SAVE: MethodSpec = MethodSpec {
    name: WORKSPACE_SAVE,
    direction: Direction::Request,
    summary: "Saves text to a file in a workspace, making the file and the folders above it \
              when they aren't there yet.",
    params: "SaveWorkspaceFileParams",
    result: "WorkspacePath",
    errors: ADD_ERRORS,
};

pub(super) const MAKE: MethodSpec = MethodSpec {
    name: WORKSPACE_MAKE,
    direction: Direction::Request,
    summary: "Makes an empty file or folder in a workspace, refusing a path already in use.",
    params: "MakeWorkspacePathParams",
    result: "WorkspacePath",
    errors: ADD_ERRORS,
};

pub(super) const MOVE: MethodSpec = MethodSpec {
    name: WORKSPACE_MOVE,
    direction: Direction::Request,
    summary: "Moves or renames a file or folder in a workspace, refusing a path already in use.",
    params: "MoveWorkspacePathParams",
    result: "WorkspacePath",
    errors: FILE_ERRORS,
};

pub(super) const DELETE: MethodSpec = MethodSpec {
    name: WORKSPACE_DELETE,
    direction: Direction::Request,
    summary: "Deletes a file, or a folder with everything in it, from a workspace.",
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
    errors: WORKSPACE_ERRORS,
};
