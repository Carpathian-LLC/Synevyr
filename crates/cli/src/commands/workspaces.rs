//! `synevyr workspace`: the folders where models write files and run code, one for each
//! playbook and one general one for answers given without a playbook.

#[cfg(test)]
mod tests;

use synevyr_protocol::Home;
use synevyr_protocol::methods::{WorkspaceFileParams, WorkspaceInfo, WorkspaceParams};
use time::OffsetDateTime;

use super::connect;
use crate::output;

/// How `workspace list` names the general workspace, which belongs to no playbook.
const GENERAL: &str = "(no playbook)";

/// `synevyr workspace list`: the general workspace first, then each playbook's.
pub async fn workspaces(home: &Home) -> anyhow::Result<()> {
    let workspaces = connect(home).await?.workspaces().await?.workspaces;
    let mut rows = vec![vec!["PLAYBOOK".into(), "FILES".into(), "BYTES".into(), "FOLDER".into()]];
    rows.extend(workspaces.into_iter().map(row));
    output::columns(&rows);
    Ok(())
}

/// `synevyr workspace files`: each file by path, with its size and when it last changed.
pub async fn workspace_files(home: &Home, params: &WorkspaceParams) -> anyhow::Result<()> {
    let listing = connect(home).await?.workspace_files(params).await?;
    let named = named(params.playbook.as_deref());
    if listing.files.is_empty() {
        output::line(&format!("No files are in {named}."));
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
        output::line(&format!("More files are in {named} than are listed here."));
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

/// `synevyr workspace delete`.
pub async fn delete_workspace_file(
    home: &Home,
    params: &WorkspaceFileParams,
) -> anyhow::Result<()> {
    connect(home).await?.delete_workspace_file(params).await?;
    let named = named(params.playbook.as_deref());
    output::line(&format!("Deleted {} from {named}.", params.path));
    Ok(())
}

/// `synevyr workspace clear`.
pub async fn clear_workspace(home: &Home, params: &WorkspaceParams) -> anyhow::Result<()> {
    connect(home).await?.clear_workspace(params).await?;
    output::line(&format!("Cleared {}.", named(params.playbook.as_deref())));
    Ok(())
}

/// One workspace as `workspace list` shows it. A count that stopped early ends in `+`.
fn row(workspace: WorkspaceInfo) -> Vec<String> {
    let playbook = workspace.playbook.unwrap_or_else(|| GENERAL.to_owned());
    let more = if workspace.more { "+" } else { "" };
    vec![
        playbook,
        format!("{}{more}", workspace.files),
        workspace.bytes.to_string(),
        workspace.folder,
    ]
}

/// The workspace of `playbook` in words, such as "Analyst's workspace".
fn named(playbook: Option<&str>) -> String {
    playbook
        .map_or_else(|| "the general workspace".to_owned(), |name| format!("{name}'s workspace"))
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
