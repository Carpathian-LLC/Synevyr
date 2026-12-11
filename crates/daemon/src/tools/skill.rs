//! The skill tools: a model lists the saved skills, reads one, and makes a new one when it
//! works out know-how worth keeping. A skill a model makes records the run or chat it came
//! from, never replaces a saved one, and joins no playbook, so a person decides where it's
//! used. Skills in a category whose level the person doesn't hold stay out of reach.

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::{Value, json};
use synevyr_protocol::methods::{Grade, SkillSpec};

use super::builtin::{Builtin, arguments_of, string as text};
use super::registry::Calling;
use crate::account_admin::{admit, require};

/// The most characters of know-how a skill a model makes may hold: room for a page of steps,
/// while one call can't fill every later briefing that includes it.
pub(crate) const MAX_MADE_SKILL_CHARS: usize = 20_000;

/// A skill tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillTool {
    /// `skill.create`.
    Create,
    /// `skill.list`.
    List,
    /// `skill.read`.
    Read,
}

impl SkillTool {
    /// Every skill tool, by name.
    pub(super) const ALL: [Self; 3] = [Self::Create, Self::List, Self::Read];

    /// The name clients and the protocol use.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Create => "skill.create",
            Self::List => "skill.list",
            Self::Read => "skill.read",
        }
    }

    /// Listing and reading change nothing. Making a skill writes only to this computer, and a
    /// person deletes it in one step, so it's G1.
    pub(super) const fn floor(self) -> Grade {
        match self {
            Self::Create => Grade::G1,
            Self::List | Self::Read => Grade::G0,
        }
    }

    /// What it does, in the words a model reads.
    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::Create => {
                "Saves a new skill: know-how a model can follow later, such as the steps for a \
                 kind of task you just worked out. Give it a short name no saved skill has, a \
                 one-line description, a category such as Research, Writing or Data, and the \
                 know-how itself, at most 20,000 characters. It never changes a saved skill and \
                 adds the skill to no playbook; the person decides where it's used."
            }
            Self::List => {
                "Lists the saved skills with each one's name, description and category, and \
                 whether a model made it. Give `category` to list only that category's."
            }
            Self::Read => "Reads one saved skill's know-how by its name.",
        }
    }

    /// Its properties, and the ones it requires.
    pub(super) fn schema(self) -> (Value, Value) {
        match self {
            Self::Create => (
                json!({
                    "name": text("A short name no saved skill has, such as Meeting notes."),
                    "description": text("One line saying what the skill helps with."),
                    "category": text("Its category, such as Research, Writing or Data."),
                    "text": {
                        "type": "string",
                        "maxLength": MAX_MADE_SKILL_CHARS,
                        "description": "The know-how: what a model does when it uses the skill."
                    }
                }),
                json!(["name", "description", "category", "text"]),
            ),
            Self::List => (
                json!({ "category": text("Only this category's skills. Leave it out for all.") }),
                json!([]),
            ),
            Self::Read => (json!({ "name": text("The skill's name.") }), json!(["name"])),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listing {
    category: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

/// A new skill as `skill.create` takes it: every field of a person's save, and nothing more,
/// so a call that names a playbook is refused rather than quietly saved in none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Made {
    name: String,
    description: String,
    category: String,
    text: String,
}

/// Runs a call of `tool` with `arguments`, where `at` says.
pub(super) async fn run(
    tool: SkillTool,
    at: &Calling<'_>,
    arguments: &Value,
) -> Result<String, String> {
    match tool {
        SkillTool::Create => create(at, arguments).await,
        SkillTool::List => list(at, arguments).await,
        SkillTool::Read => read(at, arguments).await,
    }
}

/// `skill.list`: every skill the person may use, in `category` when given.
async fn list(at: &Calling<'_>, arguments: &Value) -> Result<String, String> {
    let Listing { category } = arguments_of(Builtin::Skill(SkillTool::List), arguments)?;
    let wanted = category.as_deref().map(str::trim);
    let skills = at.store.skills().await.map_err(|e| e.to_string())?;
    let listed: Vec<Value> = skills
        .into_iter()
        .filter(|info| at.account.admitted(&info.skill.category, info.carpathian_level.as_deref()))
        .filter(|info| wanted.is_none_or(|wanted| same(wanted, &info.skill.category)))
        .map(|info| {
            json!({
                "name": info.skill.name,
                "description": info.skill.description,
                "category": info.skill.category,
                "made_by_model": info.made_in.is_some()
            })
        })
        .collect();
    Ok(json!({ "skills": listed }).to_string())
}

/// `skill.read`: one skill's know-how.
async fn read(at: &Calling<'_>, arguments: &Value) -> Result<String, String> {
    let Named { name } = arguments_of(Builtin::Skill(SkillTool::Read), arguments)?;
    let name = name.trim();
    let skills = at.store.skills().await.map_err(|e| e.to_string())?;
    let unknown = || format!("No skill is called {name}. skill_list names every saved skill.");
    let Some(found) = skills.into_iter().find(|info| info.skill.name == name) else {
        return Err(unknown());
    };
    let level = found.carpathian_level.as_deref();
    if !admit(at.account, &found.skill.category, level).await.map_err(|e| e.message)? {
        return Err(unknown());
    }
    let SkillSpec { name, description, category, text } = found.skill;
    let skill = json!({
        "name": name,
        "description": description,
        "category": category,
        "text": text
    });
    Ok(skill.to_string())
}

/// `skill.create`: a new skill, checked as a person's save is, in a category the person holds.
async fn create(at: &Calling<'_>, arguments: &Value) -> Result<String, String> {
    let Made { name, description, category, text } =
        arguments_of(Builtin::Skill(SkillTool::Create), arguments)?;
    let spec = SkillSpec { name, description, category, text };
    let spec = crate::skills::checked(&spec).map_err(|e| e.message)?;
    let length = spec.text.chars().count();
    if length > MAX_MADE_SKILL_CHARS {
        return Err(format!(
            "The know-how is {length} characters, past the {MAX_MADE_SKILL_CHARS} a skill a \
             model makes may hold. Keep the steps that matter and save it again."
        ));
    }
    require(at.account, &spec.category).await.map_err(|e| e.message)?;
    let name = spec.name.clone();
    let made = at.store.create_skill(spec, at.made_in.clone()).await.map_err(|e| e.to_string())?;
    if made.is_none() {
        return Err(format!(
            "A skill called {name} is already saved, and a model never changes one. Pick \
             another name, or read that one with skill_read."
        ));
    }
    Ok(json!({ "created": name, "playbooks": [] }).to_string())
}

/// Whether two category names match, trimmed and without case, as a level's categories are.
fn same(one: &str, other: &str) -> bool {
    one.trim().eq_ignore_ascii_case(other.trim())
}
