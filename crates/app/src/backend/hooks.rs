//! Hooks: what a workflow's runs set off, and the notices they send the person.

use std::future::pending;

use synevyr_client::ClientError;
use synevyr_protocol::methods::{HookInfo, HookNotice, SaveHookParams};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// The hooks on `workflow`, or on every workflow.
    pub async fn hooks(&self, workflow: Option<&str>) -> Result<Vec<HookInfo>, CommandError> {
        Ok(self.client().await?.hooks(workflow).await?.hooks)
    }

    /// Saves a hook, or edits the saved one `params.id` names.
    pub async fn save_hook(&self, params: &SaveHookParams) -> Result<HookInfo, CommandError> {
        Ok(self.client().await?.save_hook(params).await?)
    }

    /// Deletes hook `id`.
    pub async fn remove_hook(&self, id: u64) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_hook(id).await?)
    }

    /// Passes every notice a hook sends to `on_notice` for as long as the daemon serves this
    /// connection, and returns why it stopped.
    pub async fn watch_hooks(&self, on_notice: impl FnMut(&HookNotice)) -> CommandError {
        let mut client = match self.client().await {
            Ok(client) => client,
            Err(error) => return error,
        };
        // Nothing here cancels the watch, so it ends only with an error.
        client.watch_hooks(on_notice, pending()).await.err().unwrap_or(ClientError::Closed).into()
    }
}
