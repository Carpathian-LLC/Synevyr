//! `playbook.list`, `playbook.save` and `playbook.remove`, and how a chat or a Play finds the
//! playbook it names. `plays` checks and runs a playbook's Plays.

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

use crate::account::Account;
use crate::account_admin;
use crate::context::{Call, Shared, result};
use crate::state::{Placement, PlaybookSave, Removal, Store};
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
    playbooks
        .retain(|info| account.admitted(&info.playbook.category, info.carpathian_level.as_deref()));
    result(methods::PLAYBOOK_LIST, &PlaybooksResult { playbooks })
}

/// Checks the playbook and saves it: as an edit of the playbook saved as `replaces`, renaming
/// that one when the names differ, or as a new playbook when there's no `replaces`. An edit
/// keeps a pre-authorization the playbook already
/// held of a tool since raised to G3, which no call at G3 honors, so lowering the grade again
/// brings it back; a new pre-authorization of a tool at G3 is refused.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS`, `TOOL_NOT_FOUND` or `SKILL_NOT_FOUND` naming the first thing
/// wrong with the playbook, with `PLAYBOOK_NOT_FOUND` when `replaces` names no playbook the
/// person may see, with `READ_ONLY` when it names one Carpathian sent, or with
/// `PLAYBOOK_EXISTS` when another playbook holds its name, pointing at that param in the
/// error's data, or with `WORKSPACE_NOT_FOUND` when a new playbook names a workspace that
/// isn't there. A category or skill the person may not use is refused as one that isn't
/// there. An integration's tool is checked again in the
/// store's transaction, so an integration removed meanwhile refuses the save with
/// `TOOL_NOT_FOUND`. A refused save changes nothing.
pub async fn save(call: &Call, params: SavePlaybookParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let replaces = crate::names::replaced(params.replaces, "The playbook being edited")?;
    let kept = match &replaces {
        Some(old) => editable(shared, "/replaces", old).await?.playbook.preauthorized,
        None => Vec::new(),
    };
    let workspace = if replaces.is_none() { params.workspace } else { None };
    if let Some(id) = workspace {
        crate::workspace_admin::known(&shared.store, id).await?;
    }
    let placement = Placement { workspace, ..Placement::default() };
    let saving = Saving { spec: params.playbook, replaces, kept, placement, named_at: "/name" };
    result(methods::PLAYBOOK_SAVE, &stored(Keeper::of(shared), saving).await?)
}

/// What a playbook is looked up and saved through: the saved state, the tools a playbook may
/// offer, and the person's account. A handler takes it from [`Shared`], and a playbook tool
/// from the call it runs in, so a model's save is checked the same way as a person's.
#[derive(Clone, Copy)]
pub(crate) struct Keeper<'a> {
    /// The state store.
    pub(crate) store: &'a Store,
    /// The tools a playbook may offer.
    pub(crate) tools: &'a Registry,
    /// The person's Carpathian account.
    pub(crate) account: &'a Account,
}

impl<'a> Keeper<'a> {
    /// The keeper `shared` holds.
    pub(crate) const fn of(shared: &'a Shared) -> Self {
        Self { store: &shared.store, tools: &shared.tools, account: &shared.account }
    }
}

/// A playbook on its way into the store: `spec` as it was sent, saved over the playbook
/// `replaces` names or as a new one, with `kept` holding the tools the playbook it comes from
/// already pre-authorized.
#[derive(Debug)]
pub(crate) struct Saving {
    /// The playbook as it was sent.
    pub(crate) spec: PlaybookSpec,
    /// The playbook it's saved over, or `None` for a new one.
    pub(crate) replaces: Option<String>,
    /// The tools the playbook it comes from pre-authorized.
    pub(crate) kept: Vec<String>,
    /// Where a new playbook goes, and the playbook it's a copy of.
    pub(crate) placement: Placement,
    /// The param that holds the new name, which `PLAYBOOK_EXISTS` points at.
    pub(crate) named_at: &'static str,
}

/// Checks `saving` and writes it, the one path a save, a copy and an update share. A new or
/// renamed playbook may take the name of one Carpathian sent that the person may not see,
/// which is dropped, so a name never collides with a playbook the person can't see.
///
/// # Errors
///
/// Fails as [`save`] does for the playbook, with `PLAYBOOK_EXISTS` at `named_at`.
pub(crate) async fn stored(keeper: Keeper<'_>, saving: Saving) -> Result<PlaybookInfo, RpcError> {
    let Saving { spec, replaces, kept, mut placement, named_at } = saving;
    let raised = keeper.store.tool_grades().await?;
    let Checked { spec, integrated } = checked(spec, keeper.tools, &raised, &kept)?;
    account_admin::require_category(keeper.account, &spec.category).await?;
    let listed = spec.skills;
    let spec = PlaybookSpec { skills: crate::skills::included(&listed)?, ..spec };
    crate::skills::all_shown(keeper.store, keeper.account, &spec.skills, &listed).await?;
    let name = spec.name.clone();
    placement.over_hidden =
        replaces.as_deref() != Some(name.as_str()) && hidden_holds(keeper, &name).await?;
    let offered = integrated.iter().map(|(_, tool)| tool.clone()).collect();
    match keeper.store.save_playbook_over(spec, replaces, offered, placement).await? {
        PlaybookSave::Saved(saved) => Ok(*saved),
        PlaybookSave::NameTaken => Err(name_taken(keeper, &name, named_at).await?),
        PlaybookSave::NoSkill(skill) => Err(crate::skills::not_included(&listed, &skill)),
        PlaybookSave::NoTool(tool) => {
            let at = integrated.iter().find(|(_, offered)| *offered == tool);
            let field = at.map_or_else(|| "/tools".to_owned(), |(at, _)| format!("/tools/{at}"));
            Err(no_tool(&tool, &field))
        }
    }
}

/// Deletes a playbook no workflow runs, and forgets its memories with it.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` when there's no playbook by that name the person may see,
/// `READ_ONLY` when Carpathian sent it, or `PLAYBOOK_IN_USE`, naming the workflows, when a box
/// of a workflow runs it. Each points at `/name`.
pub async fn remove(call: &Call, params: RemovePlaybookParams) -> Result<Value, RpcError> {
    let name = params.name;
    editable(&call.shared, "/name", &name).await?;
    match call.shared.store.remove_playbook(&name).await? {
        Removal::Removed => result(methods::PLAYBOOK_REMOVE, &Value::Null),
        Removal::NotFound => Err(not_found("/name", &name)),
        Removal::InUse(users) => {
            let (which, there) =
                if users.len() == 1 { ("workflow", "there") } else { ("workflows", "of each") };
            let users = users.join(", ");
            let why =
                format!("{name} is in the {which} {users}. Take it out {there}, then remove it.");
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
    usable_by(Keeper::of(shared), field, name).await
}

/// [`usable`], through `keeper`.
///
/// # Errors
///
/// Fails as [`usable`] does.
pub(crate) async fn usable_by(
    keeper: Keeper<'_>,
    field: &str,
    name: &str,
) -> Result<PlaybookInfo, RpcError> {
    let info = keeper.store.playbook(name).await?.ok_or_else(|| not_found(field, name))?;
    let level = info.carpathian_level.as_deref();
    if account_admin::admit(keeper.account, &info.playbook.category, level).await? {
        Ok(info)
    } else {
        Err(not_found(field, name))
    }
}

/// The `PLAYBOOK_EXISTS` refusal, at `named_at`, of a save under `name`. When the playbook
/// holding the name is hidden, it says why, since the person already knows that name: it's
/// their own, saved before their level ended, or a workflow's box shows it.
async fn name_taken(keeper: Keeper<'_>, name: &str, named_at: &str) -> Result<RpcError, RpcError> {
    let info = keeper.store.playbook(name).await?;
    let shown = info.is_none_or(|info| {
        keeper.account.admitted(&info.playbook.category, info.carpathian_level.as_deref())
    });
    let why = if shown {
        format!("A playbook called {name} is already saved. Choose another name.")
    } else {
        format!(
            "A playbook called {name} is already saved, hidden until you hold its access level \
             again. Choose another name."
        )
    };
    Ok(RpcError::with_field(ErrorCode::PLAYBOOK_EXISTS, named_at, why))
}

/// Whether the playbook called `name` is one Carpathian sent at a level the person doesn't
/// hold, so a playbook of theirs may take its name.
async fn hidden_holds(keeper: Keeper<'_>, name: &str) -> Result<bool, RpcError> {
    let Some(info) = keeper.store.playbook(name).await? else {
        return Ok(false);
    };
    let level = info.carpathian_level.as_deref();
    Ok(level.is_some() && !keeper.account.admitted(&info.playbook.category, level))
}

/// The playbook `name` names, when the person may see it and change it.
///
/// # Errors
///
/// Fails as [`usable`] does, and with `READ_ONLY` at `field` when Carpathian sent it.
pub(crate) async fn editable(
    shared: &Shared,
    field: &str,
    name: &str,
) -> Result<PlaybookInfo, RpcError> {
    editable_by(Keeper::of(shared), field, name).await
}

/// [`editable`], through `keeper`.
///
/// # Errors
///
/// Fails as [`editable`] does.
pub(crate) async fn editable_by(
    keeper: Keeper<'_>,
    field: &str,
    name: &str,
) -> Result<PlaybookInfo, RpcError> {
    let info = usable_by(keeper, field, name).await?;
    if info.carpathian_level.is_some() {
        return Err(read_only(field, name));
    }
    Ok(info)
}

/// `READ_ONLY` for `name`, a playbook or skill Carpathian sent, which the param at `field`
/// holds.
pub(crate) fn read_only(field: &str, name: &str) -> RpcError {
    let why = format!("{name} comes from Carpathian, so it can't be changed or removed.");
    RpcError::with_field(ErrorCode::READ_ONLY, field, why)
}

/// `PLAYBOOK_NOT_FOUND` for `name`, which the param at `field` holds.
pub fn not_found(field: &str, name: &str) -> RpcError {
    let why = format!("No playbook is called {name}. Pick one from the playbook list.");
    RpcError::with_field(ErrorCode::PLAYBOOK_NOT_FOUND, field, why)
}

/// `description` trimmed, or an error at `/description` when it isn't one line of text or holds
/// a character that hides text on screen. Playbooks and skills each carry one.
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
pub(crate) struct Checked {
    /// The playbook as it's saved.
    pub(crate) spec: PlaybookSpec,
    /// Each integration's tool it offers, by the name clients use, with the index in `/tools`
    /// that first listed it.
    pub(crate) integrated: Vec<(usize, String)>,
}

/// `spec` as it's saved, or an error pointing at what's wrong with it. Tools are checked
/// against `tools`, at the grades `raised` holds above their floors, and saved by the names
/// clients use, each once. `kept` holds the tools the playbook being edited pre-authorized.
pub(crate) fn checked(
    spec: PlaybookSpec,
    tools: &Registry,
    raised: &HashMap<String, Grade>,
    kept: &[String],
) -> Result<Checked, RpcError> {
    let name = crate::names::named(&spec.name, "The playbook")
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
    let plays = crate::plays::checked(&name, spec.plays)?;
    let spec = PlaybookSpec {
        name,
        description,
        category,
        instructions,
        skills: spec.skills,
        tools: offered.into_iter().map(|tool| tool.name().to_owned()).collect(),
        preauthorized,
        model: crate::names::trimmed(spec.model),
        plays,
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
