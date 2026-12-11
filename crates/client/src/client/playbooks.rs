//! Playbooks: books on one topic, each with the tools its model may use and its Plays in
//! order, which a chat, a Play or a run of the playbook takes on.

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, CopyPlaybookParams, PlaybookInfo, PlaybooksResult, RemovePlaybookParams,
    RunPlaybookParams, RunSummary, SavePlaybookParams, UpdatePlaybookParams,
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

    /// Copies a playbook into a workspace, or into the Playbook Library when `params.workspace`
    /// is `None`, as a new playbook of the person's own called `params.copy`.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has that name, `WORKSPACE_NOT_FOUND`
    /// for a workspace that isn't there, or `INVALID_PARAMS` or `PLAYBOOK_EXISTS` pointing at
    /// `/as` when the new name isn't one or is taken.
    pub async fn copy_playbook(
        &mut self,
        params: &CopyPlaybookParams,
    ) -> Result<PlaybookInfo, ClientError> {
        self.call(methods::PLAYBOOK_COPY, params).await
    }

    /// Brings the workspace playbook `name` up to date with the Playbook Library playbook it's
    /// a copy of.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has that name or it's no copy of one in
    /// the Playbook Library, or `READ_ONLY` when Carpathian sent it.
    pub async fn update_playbook(&mut self, name: &str) -> Result<PlaybookInfo, ClientError> {
        let params = UpdatePlaybookParams { name: name.to_owned() };
        self.call(methods::PLAYBOOK_UPDATE, &params).await
    }

    /// Deletes a playbook no workflow uses, and forgets its memories with it.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has that name, or `PLAYBOOK_IN_USE`,
    /// naming the workflows, when a box of a workflow runs it.
    pub async fn remove_playbook(&mut self, name: &str) -> Result<(), ClientError> {
        let params = RemovePlaybookParams { name: name.to_owned() };
        self.call::<_, Value>(methods::PLAYBOOK_REMOVE, &params).await.map(drop)
    }

    /// Starts a run of a playbook's Plays in order, or of the one Play `params.play` names, with
    /// this client as its controller. The run is watched, approved and stopped like any other.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has that name, or `INVALID_PARAMS`
    /// pointing at `/play` when it has no such Play, at `/playbook` when it has no Plays, at
    /// `/automatic/<index>` when it has no Play by that name, or at `/input` when the input is
    /// blank.
    pub async fn run_playbook(
        &mut self,
        params: &RunPlaybookParams,
    ) -> Result<RunSummary, ClientError> {
        self.call(methods::PLAYBOOK_RUN, params).await
    }
}
