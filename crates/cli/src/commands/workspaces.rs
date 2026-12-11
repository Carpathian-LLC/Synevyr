//! `synevyr workspace`: the workspaces a person makes, one for each project, where chats keep
//! files and run code.

#[cfg(test)]
mod tests;

use std::io::{BufRead, Read};

use anyhow::{Context, bail};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    CreateWorkspaceParams, MakeWorkspacePathParams, MoveWorkspacePathParams, RenameWorkspaceParams,
    SaveWorkspaceFileParams, WorkspaceFileParams, WorkspaceInfo, WorkspaceParams,
};
use time::OffsetDateTime;

use super::connect;
use crate::output;

/// `synevyr workspace create`: makes the workspace and says where its folder is.
pub async fn create_workspace(home: &Home, params: &CreateWorkspaceParams) -> anyhow::Result<()> {
    let made = connect(home).await?.create_workspace(params).await?;
    output::line(&format!("Made workspace {}, {}, in {}.", made.id, made.name, made.folder));
    Ok(())
}

/// `synevyr workspace list`: each workspace by name.
pub async fn workspaces(home: &Home) -> anyhow::Result<()> {
    let workspaces = connect(home).await?.workspaces().await?.workspaces;
    if workspaces.is_empty() {
        output::line("No workspaces yet. Make one with `synevyr workspace create`.");
        return Ok(());
    }
    let mut rows = vec![["ID", "NAME", "FILES", "BYTES", "FOLDER"].map(str::to_owned).to_vec()];
    rows.extend(workspaces.into_iter().map(row));
    output::columns(&rows);
    Ok(())
}

/// `synevyr workspace rename`.
pub async fn rename_workspace(home: &Home, params: &RenameWorkspaceParams) -> anyhow::Result<()> {
    connect(home).await?.rename_workspace(params).await?;
    output::line(&format!("Renamed workspace {} to {}.", params.workspace, params.name));
    Ok(())
}

/// `synevyr workspace remove`, which asks first unless `yes` is set, since it deletes the
/// workspace's folder and every file in it.
///
/// # Errors
///
/// Fails when the answer isn't yes, or the daemon refuses the removal.
pub async fn remove_workspace(
    home: &Home,
    params: &WorkspaceParams,
    yes: bool,
) -> anyhow::Result<()> {
    let id = params.workspace;
    let question = format!("Remove workspace {id} and delete every file in it? [y/N] ");
    if !yes && !answered_yes(&question)? {
        bail!("Kept workspace {id}. Answer y, or add --yes to remove it without asking.");
    }
    connect(home).await?.remove_workspace(params).await?;
    output::line(&format!("Removed workspace {id} and deleted its folder."));
    Ok(())
}

/// `synevyr workspace files`: each file by path, with its size and when it last changed.
pub async fn workspace_files(home: &Home, params: &WorkspaceParams) -> anyhow::Result<()> {
    let listing = connect(home).await?.workspace_files(params).await?;
    let id = params.workspace;
    if listing.files.is_empty() {
        output::line(&format!("No files are in workspace {id}."));
        return Ok(());
    }
    let mut rows = vec![vec!["PATH".into(), "BYTES".into(), "CHANGED".into()]];
    rows.extend(
        listing
            .files
            .into_iter()
            .map(|file| vec![file.path, file.bytes.to_string(), changed(file.modified_at)]),
    );
    output::columns(&rows);
    if listing.truncated {
        output::line(&format!("More files are in workspace {id} than are listed here."));
    }
    Ok(())
}

/// `synevyr workspace read`: the file's text, or why it can't be shown.
pub async fn read_workspace_file(home: &Home, params: &WorkspaceFileParams) -> anyhow::Result<()> {
    let read = connect(home).await?.read_workspace_file(params).await?;
    let Some(text) = read.text else {
        output::line(&format!(
            "{} holds {} bytes that aren't text, so they can't be shown here. Open its folder, \
             from `synevyr workspace list`, to see it.",
            read.path, read.bytes
        ));
        return Ok(());
    };
    output::line(text.strip_suffix('\n').unwrap_or(&text));
    if read.truncated {
        output::line(&format!(
            "{} goes on past this point, {} bytes in all.",
            read.path, read.bytes
        ));
    }
    Ok(())
}

/// `synevyr workspace save`: saves the text read from standard input to the file `params`
/// names.
///
/// # Errors
///
/// Fails when standard input isn't text, or the daemon refuses the save.
pub async fn save_workspace_file(home: &Home, params: &WorkspaceFileParams) -> anyhow::Result<()> {
    let mut text = String::new();
    std::io::stdin().lock().read_to_string(&mut text).context("could not read the text to save")?;
    let (workspace, path) = (params.workspace, params.path.clone());
    let saved = connect(home)
        .await?
        .save_workspace_file(&SaveWorkspaceFileParams { workspace, path, text })
        .await?;
    output::line(&format!("Saved {} in workspace {workspace}.", saved.path));
    Ok(())
}

/// `synevyr workspace make`.
pub async fn make_workspace_path(
    home: &Home,
    params: &MakeWorkspacePathParams,
) -> anyhow::Result<()> {
    let made = connect(home).await?.make_workspace_path(params).await?;
    let what = if params.folder { "folder" } else { "file" };
    output::line(&format!("Made the {what} {} in workspace {}.", made.path, params.workspace));
    Ok(())
}

/// `synevyr workspace move`.
pub async fn move_workspace_path(
    home: &Home,
    params: &MoveWorkspacePathParams,
) -> anyhow::Result<()> {
    let moved = connect(home).await?.move_workspace_path(params).await?;
    output::line(&format!(
        "Moved {} to {} in workspace {}.",
        params.path, moved.path, params.workspace
    ));
    Ok(())
}

/// `synevyr workspace delete`.
pub async fn delete_workspace_file(
    home: &Home,
    params: &WorkspaceFileParams,
) -> anyhow::Result<()> {
    connect(home).await?.delete_workspace_file(params).await?;
    output::line(&format!("Deleted {} from workspace {}.", params.path, params.workspace));
    Ok(())
}

/// `synevyr workspace clear`, which asks first unless `yes` is set, since it deletes every file.
///
/// # Errors
///
/// Fails when the answer isn't yes, or the daemon refuses the clear.
pub async fn clear_workspace(
    home: &Home,
    params: &WorkspaceParams,
    yes: bool,
) -> anyhow::Result<()> {
    let id = params.workspace;
    if !yes && !answered_yes(&format!("Delete every file in workspace {id}? [y/N] "))? {
        bail!("Left workspace {id} as it was. Answer y, or add --yes to clear it without asking.");
    }
    connect(home).await?.clear_workspace(params).await?;
    output::line(&format!("Cleared workspace {id}."));
    Ok(())
}

/// Asks `question` and reads the answer from standard input. Only `y` or `yes` is yes, so an
/// empty answer, or standard input that has ended, is no.
fn answered_yes(question: &str) -> anyhow::Result<bool> {
    output::piece(question);
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer).context("could not read the answer")?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}

/// One workspace as `workspace list` shows it. A count that stopped early ends in `+`.
fn row(workspace: WorkspaceInfo) -> Vec<String> {
    let more = if workspace.more { "+" } else { "" };
    vec![
        workspace.id.to_string(),
        workspace.name,
        format!("{}{more}", workspace.files),
        workspace.bytes.to_string(),
        workspace.folder,
    ]
}

/// When a file changed, `seconds` after the Unix epoch, in UTC to the minute.
fn changed(seconds: u64) -> String {
    let at = i64::try_from(seconds).ok().and_then(|s| OffsetDateTime::from_unix_timestamp(s).ok());
    let Some(at) = at else {
        return seconds.to_string();
    };
    let (year, month, day) = (at.year(), u8::from(at.month()), at.day());
    format!("{year}-{month:02}-{day:02} {:02}:{:02} UTC", at.hour(), at.minute())
}
