//! `workspace.list`, `workspace.read` and `workspace.write`: the files a model keeps in its
//! workspace between answers. Each answer works in its playbook's workspace, or the general
//! one when it has no playbook, and every path stays inside it.

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::{Value, json};
use synevyr_sandbox::Folder;
use synevyr_sandbox::folder::FileEntry;

use super::builtin::{Builtin, MAX_OUTPUT_CHARS, arguments_of};
use crate::state::Store;
use crate::workspaces::{Workspaces, blocking};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePath {
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Write {
    path: String,
    text: String,
}

/// The workspace of an answer given with `playbook`, or with none.
pub(super) async fn workspace_of(
    workspaces: &Workspaces,
    store: &Store,
    playbook: Option<&str>,
) -> Result<Folder, String> {
    let found = workspaces.of(store, playbook).await.map_err(|e| e.to_string())?;
    found.ok_or_else(|| {
        let name = playbook.unwrap_or_default();
        format!("No playbook is called {name} any more, so there's no workspace to use.")
    })
}

/// `workspace.list`.
pub(super) async fn list(folder: &Folder, arguments: &Value) -> Result<String, String> {
    let NoArguments {} = arguments_of(Builtin::WorkspaceList, arguments)?;
    let folder = folder.clone();
    let listing = blocking(move || folder.files()).await.map_err(|e| e.to_string())?;
    Ok(listed(&listing.files, listing.truncated, MAX_OUTPUT_CHARS))
}

/// `workspace.read`.
pub(super) async fn read(folder: &Folder, arguments: &Value) -> Result<String, String> {
    let FilePath { path } = arguments_of(Builtin::WorkspaceRead, arguments)?;
    let (folder, at) = (folder.clone(), path.clone());
    let read = blocking(move || folder.read(&at, MAX_OUTPUT_CHARS)).await;
    let read = read.map_err(|e| e.to_string())?;
    let Some(text) = read.text else {
        return Err(format!(
            "{path} isn't text, so it can't be read here. Run code to read its bytes."
        ));
    };
    let (path, bytes, truncated) = (read.path, read.bytes, read.truncated);
    Ok(json!({ "path": path, "bytes": bytes, "text": text, "truncated": truncated }).to_string())
}

/// `workspace.write`.
pub(super) async fn write(folder: &Folder, arguments: &Value) -> Result<String, String> {
    let Write { path, text } = arguments_of(Builtin::WorkspaceWrite, arguments)?;
    let folder = folder.clone();
    let written = blocking(move || folder.write(&path, &text)).await;
    let written = written.map_err(|e| e.to_string())?;
    Ok(json!({ "path": written.path, "bytes": written.bytes }).to_string())
}

/// `files` as `workspace.list` returns them: as many as fit in `budget` characters, and
/// whether any were left out, here or by the listing itself.
fn listed(files: &[FileEntry], truncated: bool, budget: usize) -> String {
    let mut shown = Vec::new();
    let mut used = 0_usize;
    for file in files {
        let entry =
            json!({ "path": file.path, "bytes": file.bytes, "modified_at": file.modified_at });
        let cost = entry.to_string().len() + usize::from(!shown.is_empty());
        if used.saturating_add(cost) > budget {
            break;
        }
        used += cost;
        shown.push(entry);
    }
    let truncated = truncated || shown.len() < files.len();
    json!({ "files": shown, "truncated": truncated }).to_string()
}
