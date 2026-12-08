//! Playbooks: the roles a chat or a workflow step can take on, with the tools each may use.

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, PlaybookInfo, PlaybooksResult, RemovePlaybookParams, SavePlaybookParams,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Every playbook, by name.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn playbooks(&mut self) -> Result<PlaybooksResult, ClientError> {
        self.call(methods::PLAYBOOK_LIST, &json!({})).await
    }

    /// Saves a playbook: a new one when `params.replaces` is `None`, otherwise an edit of the
    /// saved playbook it names, renamed when the names differ.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` saying what's wrong with the playbook, `TOOL_NOT_FOUND` for
    /// a tool no one can call, `SKILL_NOT_FOUND` for a skill no one saved, or `PLAYBOOK_EXISTS`
    /// when another playbook holds its name, with [`synevyr_protocol::RpcError::field`]
    /// pointing at the param to fix.
    pub async fn save_playbook(
        &mut self,
        params: &SavePlaybookParams,
    ) -> Result<PlaybookInfo, ClientError> {
        self.call(methods::PLAYBOOK_SAVE, params).await
    }

    /// Deletes a playbook no saved workflow uses, and forgets its memories with it.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has that name, or `PLAYBOOK_IN_USE`,
    /// naming the workflows, when a saved workflow's step uses it.
    pub async fn remove_playbook(&mut self, name: &str) -> Result<(), ClientError> {
        let params = RemovePlaybookParams { name: name.to_owned() };
        self.call::<_, Value>(methods::PLAYBOOK_REMOVE, &params).await.map(drop)
    }
}
