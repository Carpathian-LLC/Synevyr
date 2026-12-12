//! `skill.list`, `skill.save` and `skill.remove`, and how `playbook.save` checks the skills a
//! playbook includes.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, RemoveSkillParams, SaveSkillParams, SkillInfo, SkillSpec, SkillsResult, SwitchSkillParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::account::Account;
use crate::account_admin;
use crate::context::{Call, Shared, result};
use crate::state::Store;

/// Every skill the person may use, by name, judged as `playbook.list` judges playbooks.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let mut skills = call.shared.store.skills().await?;
    let account = &call.shared.account;
    skills.retain(|info| account.admitted(&info.skill.category, info.carpathian_level.as_deref()));
    result(methods::SKILL_LIST, &SkillsResult { skills })
}

/// Checks the skill and saves it: as an edit of the skill saved as `replaces`, renaming that
/// one and every playbook's mention of it when the names differ, or as a new skill when there's
/// no `replaces`.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` naming the first thing wrong with the skill, with
/// `SKILL_NOT_FOUND` when `replaces` names no skill the person may see, with `READ_ONLY` when
/// it names one Carpathian sent, or with `SKILL_EXISTS` when another skill holds its name,
/// pointing at that param in the error's data. A refused save changes nothing.
pub async fn save(call: &Call, params: SaveSkillParams) -> Result<Value, RpcError> {
    let skill = checked(&params.skill)?;
    let replaces = crate::names::replaced(params.replaces, "The skill being edited")?;
    if let Some(old) = &replaces {
        editable(&call.shared, "/replaces", old).await?;
    }
    account_admin::require_category(&call.shared.account, &skill.category).await?;
    let name = skill.name.clone();
    let Some(saved) = call.shared.store.save_skill_over(skill, replaces).await? else {
        let why = format!("A skill called {name} is already saved. Choose another name.");
        return Err(RpcError::with_field(ErrorCode::SKILL_EXISTS, "/name", why));
    };
    result(methods::SKILL_SAVE, &saved)
}

/// Deletes a skill, taking it out of every playbook that includes it.
///
/// # Errors
///
/// Fails with `SKILL_NOT_FOUND` when there's no skill by that name the person may see, or
/// `READ_ONLY` when Carpathian sent it. Each points at `/name`.
pub async fn remove(call: &Call, params: RemoveSkillParams) -> Result<Value, RpcError> {
    let name = params.name;
    editable(&call.shared, "/name", &name).await?;
    if call.shared.store.remove_skill(&name).await? {
        result(methods::SKILL_REMOVE, &Value::Null)
    } else {
        Err(not_found("/name", &name))
    }
}

/// The skills `names` lists, trimmed and each once, in the order first listed. The store checks
/// each is saved when it saves the playbook, in the same transaction.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/skills/N` for the first entry that can't be a skill's name,
/// such as a blank one.
pub fn included(names: &[String]) -> Result<Vec<String>, RpcError> {
    let mut included: Vec<String> = Vec::new();
    for (at, called) in names.iter().enumerate() {
        let name = crate::names::named(called, "Every skill the playbook includes")
            .map_err(|why| RpcError::invalid_field(&format!("/skills/{at}"), why))?;
        if !included.contains(&name) {
            included.push(name);
        }
    }
    Ok(included)
}

/// `SKILL_NOT_FOUND` for `skill`, at the first place in `names`, the skills a `playbook.save`
/// listed, that holds it once trimmed.
pub fn not_included(names: &[String], skill: &str) -> RpcError {
    let at = names.iter().position(|called| called.trim() == skill).unwrap_or_default();
    not_found(&format!("/skills/{at}"), skill)
}

/// Refuses a playbook's save when one of `names`, the skills it includes, is saved but hidden
/// from the person, as though it weren't saved. `listed` is what the save listed.
///
/// # Errors
///
/// Fails with `SKILL_NOT_FOUND` at the hidden skill's place in `/skills`, and with
/// `CARPATHIAN_UNREACHABLE` when Carpathian can't confirm a level.
pub(crate) async fn all_shown(
    store: &Store,
    account: &Account,
    names: &[String],
    listed: &[String],
) -> Result<(), RpcError> {
    let saved = store.skills().await?;
    for info in saved.iter().filter(|info| names.contains(&info.skill.name)) {
        if !shown(account, info).await? {
            return Err(not_included(listed, &info.skill.name));
        }
    }
    Ok(())
}

/// Handles `skill.switch`: turns a skill off or back on in one workspace. A skill turned off
/// there isn't offered to a model working in it.
///
/// # Errors
///
/// `WORKSPACE_NOT_FOUND` when no workspace has the id, and `SKILL_NOT_FOUND` when no skill the
/// person may see has the name.
pub async fn switch(call: &Call, params: SwitchSkillParams) -> Result<Value, RpcError> {
    let store = &call.shared.store;
    crate::workspace_admin::known(store, params.workspace).await?;
    seen(&call.shared, "/name", &params.name).await?;
    store.switch_skill(params.workspace, &params.name, params.on).await?;
    result(methods::SKILL_SWITCH, &Value::Null)
}

/// Refuses changing the skill `name` unless the person may see it and Carpathian didn't send
/// it.
async fn editable(shared: &Shared, field: &str, name: &str) -> Result<(), RpcError> {
    if seen(shared, field, name).await?.carpathian_level.is_some() {
        return Err(crate::playbooks::read_only(field, name));
    }
    Ok(())
}

/// The saved skill `name`, or `SKILL_NOT_FOUND` at `field` when none is saved or the person
/// may not see it.
async fn seen(shared: &Shared, field: &str, name: &str) -> Result<SkillInfo, RpcError> {
    let saved = shared.store.skills().await?;
    let Some(info) = saved.into_iter().find(|info| info.skill.name == name) else {
        return Err(not_found(field, name));
    };
    if !shown(&shared.account, &info).await? {
        return Err(not_found(field, name));
    }
    Ok(info)
}

/// Whether the person may see `info`, asking Carpathian first when what the daemon knows is
/// too old.
async fn shown(account: &Account, info: &SkillInfo) -> Result<bool, RpcError> {
    let level = info.carpathian_level.as_deref();
    account_admin::admit(account, &info.skill.category, level).await
}

/// `SKILL_NOT_FOUND` for `name`, which the param at `field` holds.
fn not_found(field: &str, name: &str) -> RpcError {
    let why = format!("No skill is called {name}. Pick one from the skill list.");
    RpcError::with_field(ErrorCode::SKILL_NOT_FOUND, field, why)
}

/// `skill` as it's saved, or an error pointing at what's wrong with it. `skill.create` checks a
/// skill a model makes the same way.
pub(crate) fn checked(skill: &SkillSpec) -> Result<SkillSpec, RpcError> {
    let name = crate::names::named(&skill.name, "The skill")
        .map_err(|why| RpcError::invalid_field("/name", why))?;
    let description = crate::playbooks::described(&skill.description)?;
    let category = crate::playbooks::categorized(&skill.category)?;
    let text = skill.text.trim().to_owned();
    if text.is_empty() {
        let why = format!("{name} needs its know-how: what a model does when it uses the skill.");
        return Err(RpcError::invalid_field("/text", why));
    }
    Ok(SkillSpec { name, description, category, text })
}
