//! `synevyr skill`: know-how a playbook includes, such as how to triage a phishing report,
//! written once and shared by every playbook that needs it.

use anyhow::bail;
use synevyr_protocol::Home;
use synevyr_protocol::methods::SaveSkillParams;

use super::connect;
use crate::output;

/// `synevyr skill list`.
pub async fn skills(home: &Home) -> anyhow::Result<()> {
    let skills = connect(home).await?.skills().await?.skills;
    if skills.is_empty() {
        output::line("No skills saved. Save one with `synevyr skill save`.");
        return Ok(());
    }
    let mut rows = vec![vec!["NAME".into(), "DESCRIPTION".into()]];
    rows.extend(skills.into_iter().map(|info| vec![info.skill.name, info.skill.description]));
    output::columns(&rows);
    Ok(())
}

/// `synevyr skill show`: its name and description, then its text below a blank line, since it
/// runs to many lines.
pub async fn show_skill(home: &Home, name: &str) -> anyhow::Result<()> {
    let skills = connect(home).await?.skills().await?.skills;
    let Some(found) = skills.into_iter().find(|info| info.skill.name == name) else {
        bail!("No skill is called {name}. Run `synevyr skill list` to see every skill.");
    };
    let skill = found.skill;
    let description =
        if skill.description.is_empty() { "none".to_owned() } else { skill.description };
    let rows = [("Name", skill.name), ("Description", description)];
    output::columns(&rows.map(|(label, value)| vec![label.to_owned(), value]));
    output::line("");
    output::line(&skill.text);
    Ok(())
}

/// `synevyr skill save`: a new skill, or an edit of the saved one `params.replaces` names.
pub async fn save_skill(home: &Home, params: &SaveSkillParams) -> anyhow::Result<()> {
    let saved = connect(home).await?.save_skill(params).await?;
    output::line(&format!("Saved {}.", saved.skill.name));
    Ok(())
}

/// `synevyr skill remove`.
pub async fn remove_skill(home: &Home, name: &str) -> anyhow::Result<()> {
    connect(home).await?.remove_skill(name).await?;
    output::line(&format!("Removed {name}."));
    Ok(())
}
