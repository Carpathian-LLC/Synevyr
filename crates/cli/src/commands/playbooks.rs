//! `synevyr playbook`: books on one topic, each with its instructions, the tools its model may
//! call and its Plays in order.

use anyhow::bail;
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    CopyPlaybookParams, PlayKind, PlaySpec, RunPlaybookParams, SavePlaybookParams,
};

use super::{connect, filed, or_none};
use crate::output;

/// `synevyr playbook list`: every playbook, or only those in `category`, filed by category.
pub async fn playbooks(home: &Home, category: Option<&str>) -> anyhow::Result<()> {
    let playbooks = connect(home).await?.playbooks().await?.playbooks;
    if playbooks.is_empty() {
        output::line("No playbooks saved. Save one with `synevyr playbook save`.");
        return Ok(());
    }
    let playbooks = filed(playbooks, category, |info| &info.playbook.category);
    if let Some(category) = category.filter(|_| playbooks.is_empty()) {
        output::line(&format!(
            "No playbooks in the category {}. Run `synevyr playbook list` to see every playbook.",
            category.trim()
        ));
        return Ok(());
    }
    let header = ["CATEGORY", "NAME", "TOOLS", "PLAYS", "DESCRIPTION"];
    let mut rows = vec![header.map(str::to_owned).to_vec()];
    rows.extend(playbooks.into_iter().map(|info| {
        let playbook = info.playbook;
        let (tools, plays) = (playbook.tools.len().to_string(), playbook.plays.len().to_string());
        vec![or_none(playbook.category), playbook.name, tools, plays, playbook.description]
    }));
    output::columns(&rows);
    Ok(())
}

/// `synevyr playbook show`: each field on a line of its own, then the instructions below a
/// blank line, since they run to many lines.
pub async fn show_playbook(home: &Home, name: &str) -> anyhow::Result<()> {
    let playbooks = connect(home).await?.playbooks().await?.playbooks;
    let Some(found) = playbooks.into_iter().find(|info| info.playbook.name == name) else {
        bail!("No playbook is called {name}. Run `synevyr playbook list` to see every playbook.");
    };
    let playbook = found.playbook;
    let mut rows = vec![("Name", playbook.name.clone())];
    rows.extend(found.workspace.map(|id| ("Workspace", id.to_string())));
    let copy_of = found.copied_from.map(|source| copy_line(&playbook.name, &source, found.behind));
    rows.extend(copy_of.map(|line| ("Copy of", line)));
    rows.extend([
        ("Description", or_none(playbook.description)),
        ("Category", or_none(playbook.category)),
        ("Skills", names_or_none(&playbook.skills)),
        ("Tools", names_or_none(&playbook.tools)),
        ("Pre-authorized", names_or_none(&playbook.preauthorized)),
        ("Model", playbook.model.unwrap_or_else(|| "not set".to_owned())),
        ("Plays", names_or_none(&playbook.plays.iter().map(play_line).collect::<Vec<_>>())),
    ]);
    let rows: Vec<_> =
        rows.into_iter().map(|(label, value)| vec![label.to_owned(), value]).collect();
    output::columns(&rows);
    output::line("");
    output::line(&playbook.instructions);
    Ok(())
}

/// `synevyr playbook save`: a new playbook, or an edit of the saved one `params.replaces`
/// names.
pub async fn save_playbook(home: &Home, params: &SavePlaybookParams) -> anyhow::Result<()> {
    let saved = connect(home).await?.save_playbook(params).await?;
    output::line(&format!("Saved {}.", saved.playbook.name));
    Ok(())
}

/// `synevyr playbook copy`: says where the copy went.
pub async fn copy_playbook(home: &Home, params: &CopyPlaybookParams) -> anyhow::Result<()> {
    let copied = connect(home).await?.copy_playbook(params).await?;
    let place = copied
        .workspace
        .map_or_else(|| "the Playbook Library".to_owned(), |id| format!("workspace {id}"));
    output::line(&format!("Copied {} to {} in {place}.", params.name, copied.playbook.name));
    Ok(())
}

/// `synevyr playbook update`.
pub async fn update_playbook(home: &Home, name: &str) -> anyhow::Result<()> {
    let updated = connect(home).await?.update_playbook(name).await?;
    let source = updated.copied_from.unwrap_or_default();
    output::line(&format!("Updated {name} from {source} in the Playbook Library."));
    Ok(())
}

/// The "Copy of" line of `synevyr playbook show` for the playbook `name`, a copy of `source`
/// that's `behind` when `source` changed since.
fn copy_line(name: &str, source: &str, behind: bool) -> String {
    if behind {
        format!("{source}, which changed since. Run `synevyr playbook update {name}` to catch up.")
    } else {
        source.to_owned()
    }
}

/// `synevyr playbook run`: starts the run and says which one, since it goes on in the daemon.
/// With `every_automatic`, every Play of the playbook runs automatically this time.
pub async fn run_playbook(
    home: &Home,
    params: &RunPlaybookParams,
    every_automatic: bool,
) -> anyhow::Result<()> {
    let mut client = connect(home).await?;
    let mut params = params.clone();
    if every_automatic {
        let playbooks = client.playbooks().await?.playbooks;
        let found = playbooks.into_iter().find(|info| info.playbook.name == params.playbook);
        let plays = found.map(|info| info.playbook.plays).unwrap_or_default();
        params.automatic.extend(plays.into_iter().map(|play| play.name));
    }
    let run = client.run_playbook(&params).await?;
    let what = match &run.play {
        Some(play) => format!("{play} in {}", run.playbook),
        None => run.playbook.clone(),
    };
    output::line(&format!(
        "Started run {} of {what}. Follow it, and give your OK when it asks, on the Runs page.",
        run.id
    ));
    Ok(())
}

/// A Play by its name, with whether it runs automatically or waits for an OK.
fn play_line(play: &PlaySpec) -> String {
    let how = match (play.kind, play.automatic) {
        (PlayKind::Model | PlayKind::Approval, true) => " (runs automatically)",
        (PlayKind::Approval, false) => " (waits for your OK)",
        (PlayKind::Model, false) => "",
        (PlayKind::Review, _) => " (reviews the run)",
    };
    format!("{}{how}", play.name)
}

/// `synevyr playbook remove`.
pub async fn remove_playbook(home: &Home, name: &str) -> anyhow::Result<()> {
    connect(home).await?.remove_playbook(name).await?;
    output::line(&format!("Removed {name}."));
    Ok(())
}

/// The skills or tools `names` lists, comma separated, or `none`.
fn names_or_none(names: &[String]) -> String {
    or_none(names.join(", "))
}
