//! `playbook.list`, `playbook.save` and `playbook.remove`, and how a chat or a workflow step
//! finds the playbook it names.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use serde_json::Value;
use synevyr_protocol::hidden::hidden;
use synevyr_protocol::methods::{
    self, Grade, PlaybookInfo, PlaybookSpec, PlaybooksResult, RemovePlaybookParams,
    SavePlaybookParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::account_admin;
use crate::context::{Call, Shared, result};
use crate::state::{PlaybookSave, Removal};
use crate::tool_admin::{found, no_tool};
use crate::tools::{Registry, Tool};

/// Every playbook the person may use, by name, judged on what the daemon holds and never
/// fetched. One whose level they don't hold, or that Carpathian hasn't confirmed lately, is
/// left out.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let mut playbooks = call.shared.store.playbooks().await?;
    let account = &call.shared.account;
    playbooks.retain(|info| {
        account.admitted(&info.playbook.category, info.carpathian_level.as_deref())
    });
    result(methods::PLAYBOOK_LIST, &PlaybooksResult { playbooks })
}

/// Checks the playbook and saves it: as an edit of the playbook saved as `replaces`, renaming
/// that one when the names differ, or as a new playbook when there's no `replaces`. These are
/// the rules `workflow.save` follows. An edit keeps a pre-authorization the playbook already
/// held of a tool since raised to G3, which no call at G3 honors, so lowering the grade again
/// brings it back; a new pre-authorization of a tool at G3 is refused.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS`, `TOOL_NOT_FOUND` or `SKILL_NOT_FOUND` naming the first thing
/// wrong with the playbook, or with `PLAYBOOK_EXISTS` when another playbook holds its name,
/// pointing at that param in the error's data. An integration's tool is checked again in the
/// store's transaction, so an integration removed meanwhile refuses the save with
/// `TOOL_NOT_FOUND`. A refused save changes nothing.
pub async fn save(call: &Call, params: SavePlaybookParams) -> Result<Value, RpcError> {
    let store = &call.shared.store;
    let replaces = crate::workflows::replaced(params.replaces, "The playbook being edited")?;
    let kept = match &replaces {
        Some(old) => store.playbook(old).await?.map(|info| info.playbook.preauthorized),
        None => None,
    };
    let raised = store.tool_grades().await?;
    let Checked { spec, integrated } =
        checked(params.playbook, &call.shared.tools, &raised, &kept.unwrap_or_default())?;
    let listed = spec.skills;
    let spec = PlaybookSpec { skills: crate::skills::included(&listed)?, ..spec };
    let name = spec.name.clone();
    let offered = integrated.iter().map(|(_, tool)| tool.clone()).collect();
    match call.shared.store.save_playbook_over(spec, replaces, offered).await? {
        PlaybookSave::Saved(saved) => result(methods::PLAYBOOK_SAVE, &saved),
        PlaybookSave::NameTaken => {
            let why = format!("A playbook called {name} is already saved. Choose another name.");
            Err(RpcError::with_field(ErrorCode::PLAYBOOK_EXISTS, "/name", why))
        }
        PlaybookSave::NoSkill(skill) => Err(crate::skills::not_included(&listed, &skill)),
        PlaybookSave::NoTool(tool) => {
            let at = integrated.iter().find(|(_, offered)| *offered == tool);
            let field = at.map_or_else(|| "/tools".to_owned(), |(at, _)| format!("/tools/{at}"));
            Err(no_tool(&tool, &field))
        }
    }
}

/// Deletes a playbook no saved workflow uses, and forgets its memories with it.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` when there's no playbook by that name, or with
/// `PLAYBOOK_IN_USE`, naming the workflows, when a saved workflow's step uses it. Both point
/// at `/name`.
pub async fn remove(call: &Call, params: RemovePlaybookParams) -> Result<Value, RpcError> {
    let name = params.name;
    match call.shared.store.remove_playbook(&name).await? {
        Removal::Removed => result(methods::PLAYBOOK_REMOVE, &Value::Null),
        Removal::NotFound => Err(not_found("/name", &name)),
        Removal::InUse(workflows) => {
            let why = format!(
                "{name} is used by a step in {}. Pick another playbook for those steps, then \
                 remove it.",
                workflows.join(", ")
            );
            Err(RpcError::with_field(ErrorCode::PLAYBOOK_IN_USE, "/name", why))
        }
    }
}

/// The playbook `name` names, when the person may use it.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `field` when no playbook has that name or the person
/// doesn't hold the level it needs, the same error either way, and with
/// `CARPATHIAN_UNREACHABLE` when it's gated and Carpathian can't confirm the level.
pub async fn usable(shared: &Shared, field: &str, name: &str) -> Result<PlaybookInfo, RpcError> {
    let info = shared.store.playbook(name).await?.ok_or_else(|| not_found(field, name))?;
    let level = info.carpathian_level.as_deref();
    if account_admin::admit(&shared.account, &info.playbook.category, level).await? {
        Ok(info)
    } else {
        Err(not_found(field, name))
    }
}

/// `PLAYBOOK_NOT_FOUND` for `name`, which the param at `field` holds.
pub fn not_found(field: &str, name: &str) -> RpcError {
    let why = format!("No playbook is called {name}. Pick one from the playbook list.");
    RpcError::with_field(ErrorCode::PLAYBOOK_NOT_FOUND, field, why)
}

/// `description` trimmed, or an error at `/description` when it isn't one line of text or holds
/// a character that hides text on screen. Playbooks, skills and workflows each carry one.
pub(crate) fn described(description: &str) -> Result<String, RpcError> {
    one_line(description, "description")
}

/// `category` trimmed, empty for none, or an error at `/category` when it isn't one line of text
/// or holds a character that hides text on screen. Playbooks and skills each carry one.
pub(crate) fn categorized(category: &str) -> Result<String, RpcError> {
    one_line(category, "category")
}

/// `text` trimmed, or an error at the param `field` when it isn't one line of text or holds a
/// character that hides text on screen.
fn one_line(text: &str, field: &str) -> Result<String, RpcError> {
    let text = text.trim().to_owned();
    if text.chars().any(|c| hidden(c).is_some()) {
        let why = format!(
            "The {field} has a line break, tab or other hidden character. Use one line of text."
        );
        return Err(RpcError::invalid_field(&format!("/{field}"), why));
    }
    Ok(text)
}

/// A playbook checked and ready to save.
#[derive(Debug)]
struct Checked {
    /// The playbook as it's saved.
    spec: PlaybookSpec,
    /// Each integration's tool it offers, by the name clients use, with the index in `/tools`
    /// that first listed it.
    integrated: Vec<(usize, String)>,
}

/// `spec` as it's saved, or an error pointing at what's wrong with it. Tools are checked
/// against `tools`, at the grades `raised` holds above their floors, and saved by the names
/// clients use, each once. `kept` holds the tools the playbook being edited pre-authorized.
fn checked(
    spec: PlaybookSpec,
    tools: &Registry,
    raised: &HashMap<String, Grade>,
    kept: &[String],
) -> Result<Checked, RpcError> {
    let name = crate::workflows::named(&spec.name, "The playbook")
        .map_err(|why| RpcError::invalid_field("/name", why))?;
    let description = described(&spec.description)?;
    let category = categorized(&spec.category)?;
    let instructions = spec.instructions.trim().to_owned();
    if instructions.is_empty() {
        let why = format!("{name} needs instructions: what the model does in this role, and how.");
        return Err(RpcError::invalid_field("/instructions", why));
    }
    let listed = offered(&spec.tools, tools)?;
    let integrated = listed.iter().filter_map(|(at, tool)| match tool {
        Tool::Integrated(tool) => Some((*at, tool.name.clone())),
        Tool::Builtin(_) => None,
    });
    let integrated = integrated.collect();
    let offered: Vec<Tool> = listed.into_iter().map(|(_, tool)| tool).collect();
    let preauthorized = preauthorized(&spec.preauthorized, &offered, tools, raised, kept)?;
    let spec = PlaybookSpec {
        name,
        description,
        category,
        instructions,
        skills: spec.skills,
        tools: offered.into_iter().map(|tool| tool.name().to_owned()).collect(),
        preauthorized,
        model: crate::workflows::trimmed(spec.model),
    };
    Ok(Checked { spec, integrated })
}

/// The tools `names` lists, each once, in the order first listed, with the index that first
/// listed each.
fn offered(names: &[String], tools: &Registry) -> Result<Vec<(usize, Tool)>, RpcError> {
    let mut offered: Vec<(usize, Tool)> = Vec::new();
    for (at, called) in names.iter().enumerate() {
        let field = format!("/tools/{at}");
        let tool = tool_at(tools, called, "Every tool the playbook offers", &field)?;
        if !offered.iter().any(|(_, listed)| *listed == tool) {
            offered.push((at, tool));
        }
    }
    Ok(offered)
}

/// The tool `called` names, which the param at `field` holds, or an error there:
/// `INVALID_PARAMS` saying `what` needs a name when it's blank, or `TOOL_NOT_FOUND`.
fn tool_at(tools: &Registry, called: &str, what: &str, field: &str) -> Result<Tool, RpcError> {
    let name = called.trim();
    if name.is_empty() {
        return Err(RpcError::invalid_field(field, format!("{what} needs a name.")));
    }
    found(tools, name, field)
}

/// The tools `names` lists by the names clients use, each once, when each is one the playbook
/// `offered` and runs below G3 at the grades `raised` holds, or is one `kept` lists: a tool
/// the playbook already pre-authorized before it was raised to G3.
fn preauthorized(
    names: &[String],
    offered: &[Tool],
    tools: &Registry,
    raised: &HashMap<String, Grade>,
    kept: &[String],
) -> Result<Vec<String>, RpcError> {
    let mut preauthorized = Vec::new();
    for (at, called) in names.iter().enumerate() {
        let field = format!("/preauthorized/{at}");
        let tool = tool_at(tools, called, "Every tool the playbook pre-authorizes", &field)?;
        let name = tool.name();
        if !offered.contains(&tool) {
            let why =
                format!("{name} isn't one of the playbook's tools. Add it to the tools first.");
            return Err(RpcError::invalid_field(&field, why));
        }
        if tool.graded(raised) >= Grade::G3 && !kept.iter().any(|held| held == name) {
            let why =
                format!("{name} runs at G3, and a playbook can't pre-authorize a tool at G3.");
            return Err(RpcError::invalid_field(&field, why));
        }
        if !preauthorized.iter().any(|kept| kept == name) {
            preauthorized.push(name.to_owned());
        }
    }
    Ok(preauthorized)
}
