//! Skills: reusable know-how a playbook includes after its instructions.

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, RemoveSkillParams, SaveSkillParams, SkillInfo, SkillsResult, SwitchSkillParams,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Every skill, by name.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn skills(&mut self) -> Result<SkillsResult, ClientError> {
        self.call(methods::SKILL_LIST, &json!({})).await
    }

    /// Saves a skill: a new one when `params.replaces` is `None`, otherwise an edit of the
    /// saved skill it names, renamed when the names differ, along with every playbook that
    /// includes it.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` saying what's wrong with the skill, or `SKILL_EXISTS` when
    /// another skill holds its name, with [`synevyr_protocol::RpcError::field`] pointing at the
    /// param to fix.
    pub async fn save_skill(&mut self, params: &SaveSkillParams) -> Result<SkillInfo, ClientError> {
        self.call(methods::SKILL_SAVE, params).await
    }

    /// Deletes a skill and takes it out of every playbook that includes it.
    ///
    /// # Errors
    ///
    /// Fails with `SKILL_NOT_FOUND` when no skill has that name, or `READ_ONLY` for one
    /// Carpathian sent.
    pub async fn remove_skill(&mut self, name: &str) -> Result<(), ClientError> {
        let params = RemoveSkillParams { name: name.to_owned() };
        self.call::<_, Value>(methods::SKILL_REMOVE, &params).await.map(drop)
    }

    /// Turns a skill off in one workspace, or back on. A model working there isn't offered a
    /// skill turned off.
    ///
    /// # Errors
    ///
    /// Fails with `SKILL_NOT_FOUND` at `/name` when no skill has that name, or
    /// `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id.
    pub async fn switch_skill(&mut self, params: &SwitchSkillParams) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::SKILL_SWITCH, params).await.map(drop)
    }
}
