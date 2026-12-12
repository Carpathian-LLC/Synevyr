//! The playbook tools: a model lists the playbooks a chat may use, reads one with its Plays,
//! makes a new one in the chat's workspace, and changes one there. Every save goes through
//! the same checks as a person's on the Playbooks page. A model only ever changes playbooks in
//! its own workspace, so the Playbook Library and Carpathian's playbooks stay as they are.

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::{Value, json};
use synevyr_protocol::methods::{Grade, PlaySpec, PlaybookInfo, PlaybookSpec};

use super::builtin::{Builtin, arguments_of, string as text};
use super::registry::{Calling, Registry};
use crate::playbooks::{Keeper, Saving, editable_by, stored, usable_by};
use crate::state::Placement;

/// A playbook tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybookTool {
    /// `playbook.create`.
    Create,
    /// `playbook.edit`.
    Edit,
    /// `playbook.list`.
    List,
    /// `playbook.read`.
    Read,
}

impl PlaybookTool {
    /// Every playbook tool, by name.
    pub(super) const ALL: [Self; 4] = [Self::Create, Self::Edit, Self::List, Self::Read];

    /// The name clients and the protocol use.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Create => "playbook.create",
            Self::Edit => "playbook.edit",
            Self::List => "playbook.list",
            Self::Read => "playbook.read",
        }
    }

    /// Listing and reading change nothing. A save writes only to this computer, in the chat's
    /// workspace, and a person deletes or edits it in one step, so it's G1.
    pub(super) const fn floor(self) -> Grade {
        match self {
            Self::Create | Self::Edit => Grade::G1,
            Self::List | Self::Read => Grade::G0,
        }
    }

    /// What it does, in the words a model reads.
    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::Create => {
                "Saves a new playbook in this chat's workspace. A playbook covers one topic, \
                 such as Port Testing, and holds Plays: the parts a run goes through in order. \
                 Each Play is a model Play with instructions, an approval Play where the run \
                 waits for the person's OK, or a review Play that suggests improvements from \
                 the run so far. Give it a name no playbook has, one line on what it's for, \
                 and the instructions the model is told first."
            }
            Self::Edit => {
                "Changes a playbook in this chat's workspace. Give its name and only what \
                 changes; anything left out stays. `plays` replaces the whole list, so read \
                 the playbook first and send every Play you keep."
            }
            Self::List => {
                "Lists the playbooks this chat may use: the ones in its workspace and the ones \
                 in the Playbook Library, with each one's Plays by name."
            }
            Self::Read => "Reads one playbook by name: its instructions, skills, tools and Plays.",
        }
    }

    /// Its properties, and the ones it requires.
    pub(super) fn schema(self) -> (Value, Value) {
        match self {
            Self::Create => (made_properties(), json!(["name", "description", "instructions"])),
            Self::Edit => (made_properties(), json!(["name"])),
            Self::List => (json!({}), json!([])),
            Self::Read => (json!({ "name": text("The playbook's name.") }), json!(["name"])),
        }
    }
}

/// The properties a new playbook, or a change to one, holds.
fn made_properties() -> Value {
    let names =
        |what: &str| json!({ "type": "array", "items": { "type": "string" }, "description": what });
    json!({
        "name": text("A short name, such as Port Testing."),
        "description": text("One line on what it's for."),
        "category": text("Its group, such as Defense or Research. Leave it out for none."),
        "instructions": text("What the model is told first, before every Play."),
        "skills": names("Saved skills it includes, by name. skill_list names them."),
        "tools": names("The only tools its model is offered, by name, such as web.fetch."),
        "plays": {
            "type": "array",
            "description": "Its Plays, in the order a run goes through them.",
            "items": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "name": text("A name unique in the playbook, such as Enumerate ports."),
                    "kind": { "type": "string", "enum": ["model", "approval", "review"] },
                    "instructions": text("What the model works toward. Empty for approval."),
                    "automatic": {
                        "type": "boolean",
                        "description": "Runs without stopping for the person. Only when asked."
                    }
                },
                "required": ["name", "kind"]
            }
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

/// A playbook as `playbook.create` takes it, or what `playbook.edit` changes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Made {
    name: String,
    description: Option<String>,
    category: Option<String>,
    instructions: Option<String>,
    skills: Option<Vec<String>>,
    tools: Option<Vec<String>>,
    plays: Option<Vec<PlaySpec>>,
}

impl Made {
    /// `spec` with what this holds in place of its own.
    fn over(self, spec: PlaybookSpec) -> PlaybookSpec {
        PlaybookSpec {
            name: self.name,
            description: self.description.unwrap_or(spec.description),
            category: self.category.unwrap_or(spec.category),
            instructions: self.instructions.unwrap_or(spec.instructions),
            skills: self.skills.unwrap_or(spec.skills),
            tools: self.tools.unwrap_or(spec.tools),
            plays: self.plays.unwrap_or(spec.plays),
            ..spec
        }
    }
}

/// Runs a call of `tool` with `arguments`, where `at` says, checking tools against `tools`.
pub(super) async fn run(
    tool: PlaybookTool,
    at: &Calling<'_>,
    tools: &Registry,
    arguments: &Value,
) -> Result<String, String> {
    let keeper = Keeper { store: at.store, tools, account: at.account };
    match tool {
        PlaybookTool::Create => create(keeper, at.workspace, arguments).await,
        PlaybookTool::Edit => edit(keeper, at.workspace, arguments).await,
        PlaybookTool::List => list(keeper, at.workspace).await,
        PlaybookTool::Read => read(keeper, at.workspace, arguments).await,
    }
}

/// Whether a chat working in `workspace` sees `info`: one in its workspace or the Library.
const fn seen_from(info: &PlaybookInfo, workspace: Option<u64>) -> bool {
    match info.workspace {
        None => true,
        Some(id) => matches!(workspace, Some(here) if here == id),
    }
}

/// `playbook.list`: the playbooks the person may use, in the chat's workspace or the Library.
async fn list(keeper: Keeper<'_>, workspace: Option<u64>) -> Result<String, String> {
    let saved = keeper.store.playbooks().await.map_err(|e| e.to_string())?;
    let listed: Vec<Value> = saved
        .iter()
        .filter(|info| seen_from(info, workspace))
        .filter(|info| {
            keeper.account.admitted(&info.playbook.category, info.carpathian_level.as_deref())
        })
        .map(|info| {
            let plays: Vec<&str> = info.playbook.plays.iter().map(|p| p.name.as_str()).collect();
            json!({
                "name": info.playbook.name,
                "description": info.playbook.description,
                "category": info.playbook.category,
                "in": if info.workspace.is_some() { "workspace" } else { "Playbook Library" },
                "plays": plays
            })
        })
        .collect();
    Ok(json!({ "playbooks": listed }).to_string())
}

/// `playbook.read`: one playbook the chat sees, whole.
async fn read(
    keeper: Keeper<'_>,
    workspace: Option<u64>,
    arguments: &Value,
) -> Result<String, String> {
    let Named { name } = arguments_of(Builtin::Playbook(PlaybookTool::Read), arguments)?;
    let info = usable_by(keeper, "/name", name.trim()).await.map_err(|e| e.message)?;
    if !seen_from(&info, workspace) {
        return Err(crate::playbooks::not_found("/name", name.trim()).message);
    }
    serde_json::to_string(&info.playbook).map_err(|e| e.to_string())
}

/// `playbook.create`: a new playbook in the chat's workspace, checked as a person's save is.
async fn create(
    keeper: Keeper<'_>,
    workspace: Option<u64>,
    arguments: &Value,
) -> Result<String, String> {
    let made: Made = arguments_of(Builtin::Playbook(PlaybookTool::Create), arguments)?;
    let Some(id) = workspace else {
        return Err("This chat has no workspace, so there's nowhere to save a playbook. The \
                    person picks one at the top of the sidebar."
            .to_owned());
    };
    let empty = PlaybookSpec {
        name: String::new(),
        description: String::new(),
        category: String::new(),
        instructions: String::new(),
        skills: Vec::new(),
        tools: Vec::new(),
        preauthorized: Vec::new(),
        model: None,
        plays: Vec::new(),
    };
    let spec = made.over(empty);
    let placement = Placement { workspace: Some(id), ..Placement::default() };
    let saving = Saving { spec, replaces: None, kept: Vec::new(), placement, named_at: "/name" };
    let saved = stored(keeper, saving).await.map_err(|e| e.message)?;
    Ok(json!({ "created": saved.playbook.name, "plays": saved.playbook.plays.len() }).to_string())
}

/// `playbook.edit`: what the call names, changed in a playbook of the chat's workspace.
async fn edit(
    keeper: Keeper<'_>,
    workspace: Option<u64>,
    arguments: &Value,
) -> Result<String, String> {
    let made: Made = arguments_of(Builtin::Playbook(PlaybookTool::Edit), arguments)?;
    let name = made.name.trim().to_owned();
    let info = editable_by(keeper, "/name", &name).await.map_err(|e| e.message)?;
    if info.workspace.is_none() || info.workspace != workspace {
        let why = if info.workspace.is_none() {
            format!(
                "{name} is in the Playbook Library, so it wasn't changed. A model changes only \
                 the playbooks in its own workspace."
            )
        } else {
            crate::playbooks::not_found("/name", &name).message
        };
        return Err(why);
    }
    let kept = info.playbook.preauthorized.clone();
    let spec = Made { name: name.clone(), ..made }.over(info.playbook);
    let placement = Placement::default();
    let saving = Saving { spec, replaces: Some(name), kept, placement, named_at: "/name" };
    let saved = stored(keeper, saving).await.map_err(|e| e.message)?;
    let plays: Vec<&str> = saved.playbook.plays.iter().map(|p| p.name.as_str()).collect();
    Ok(json!({ "changed": saved.playbook.name, "plays": plays }).to_string())
}
