//! `synevyr playbook`: the roles a chat or a workflow step takes on, each with its
//! instructions and the tools it may call.

use anyhow::bail;
use synevyr_protocol::Home;
use synevyr_protocol::methods::SavePlaybookParams;

use super::connect;
use crate::output;

/// `synevyr playbook list`.
pub async fn playbooks(home: &Home) -> anyhow::Result<()> {
    let playbooks = connect(home).await?.playbooks().await?.playbooks;
    if playbooks.is_empty() {
        output::line("No playbooks saved. Save one with `synevyr playbook save`.");
        return Ok(());
    }
    let mut rows = vec![vec!["NAME".into(), "TOOLS".into(), "DESCRIPTION".into()]];
    rows.extend(playbooks.into_iter().map(|info| {
        let playbook = info.playbook;
        vec![playbook.name, playbook.tools.len().to_string(), playbook.description]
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
    let description =
        if playbook.description.is_empty() { "none".to_owned() } else { playbook.description };
    let rows = [
        ("Name", playbook.name),
        ("Description", description),
        ("Skills", names_or_none(&playbook.skills)),
        ("Tools", names_or_none(&playbook.tools)),
        ("Pre-authorized", names_or_none(&playbook.preauthorized)),
        ("Model", playbook.model.unwrap_or_else(|| "not set".to_owned())),
    ];
    output::columns(&rows.map(|(label, value)| vec![label.to_owned(), value]));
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

/// `synevyr playbook remove`.
pub async fn remove_playbook(home: &Home, name: &str) -> anyhow::Result<()> {
    connect(home).await?.remove_playbook(name).await?;
    output::line(&format!("Removed {name}."));
    Ok(())
}

/// The skills or tools `names` lists, comma separated, or `none`.
fn names_or_none(names: &[String]) -> String {
    if names.is_empty() { "none".to_owned() } else { names.join(", ") }
}
