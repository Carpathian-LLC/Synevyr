//! `synevyr skill`: know-how a playbook includes, such as how to triage a phishing report,
//! written once and shared by every playbook that needs it.

use anyhow::bail;
use synevyr_protocol::Home;
use synevyr_protocol::methods::SaveSkillParams;

use super::{connect, filed, or_none};
use crate::output;

/// `synevyr skill list`: every skill, or only those in `category`, filed by category.
pub async fn skills(home: &Home, category: Option<&str>) -> anyhow::Result<()> {
    let skills = connect(home).await?.skills().await?.skills;
    if skills.is_empty() {
        output::line("No skills saved. Save one with `synevyr skill save`.");
        return Ok(());
    }
    let skills = filed(skills, category, |info| &info.skill.category);
    if let Some(category) = category.filter(|_| skills.is_empty()) {
        output::line(&format!(
            "No skills in the category {}. Run `synevyr skill list` to see every skill.",
            category.trim()
        ));
        return Ok(());
    }
    let mut rows = vec![["CATEGORY", "NAME", "DESCRIPTION"].map(str::to_owned).to_vec()];
    rows.extend(skills.into_iter().map(|info| {
        let skill = info.skill;
        vec![or_none(skill.category), skill.name, skill.description]
    }));
    output::columns(&rows);
    Ok(())
}

/// `synevyr skill show`: its name, description and category, then its text below a blank line,
/// since it runs to many lines.
pub async fn show_skill(home: &Home, name: &str) -> anyhow::Result<()> {
    let skills = connect(home).await?.skills().await?.skills;
    let Some(found) = skills.into_iter().find(|info| info.skill.name == name) else {
        bail!("No skill is called {name}. Run `synevyr skill list` to see every skill.");
    };
    let skill = found.skill;
    let rows = [
        ("Name", skill.name),
        ("Description", or_none(skill.description)),
        ("Category", or_none(skill.category)),
    ];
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
