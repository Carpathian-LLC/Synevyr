//! Hooks: what a workflow's runs set off when one finishes, fails or waits on a person, and
//! the stream of notices they send.

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, HookInfo, HookNotice, HookNotifiedParams, HookParams, HooksResult, ListHooksParams,
    SaveHookParams,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// The hooks on one workflow, or on every workflow.
    ///
    /// # Errors
    ///
    /// Fails with `WORKFLOW_NOT_FOUND` when the workflow named isn't saved.
    pub async fn hooks(&mut self, workflow: Option<&str>) -> Result<HooksResult, ClientError> {
        let params = ListHooksParams { workflow: workflow.map(str::to_owned) };
        self.call(methods::HOOK_LIST, &params).await
    }

    /// Saves a hook: a new one when `params.id` is `None`, otherwise an edit of that hook.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` at `/starts`, `WORKFLOW_NOT_FOUND` for a workflow no one
    /// saved, or `HOOK_NOT_FOUND` when no hook has the id.
    pub async fn save_hook(&mut self, params: &SaveHookParams) -> Result<HookInfo, ClientError> {
        self.call(methods::HOOK_SAVE, params).await
    }

    /// Deletes hook `id`.
    ///
    /// # Errors
    ///
    /// Fails with `HOOK_NOT_FOUND` when no hook has that id.
    pub async fn remove_hook(&mut self, id: u64) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::HOOK_REMOVE, &HookParams { id }).await.map(drop)
    }

    /// Calls `on_notice` with every notice a hook sends until `cancel` completes, then
    /// returns once the daemon confirms the stream ended.
    ///
    /// # Errors
    ///
    /// Fails with `CANCELLED` once cancelled, the only way the stream ends, or when the
    /// connection breaks.
    pub async fn watch_hooks(
        &mut self,
        mut on_notice: impl FnMut(&HookNotice),
        cancel: impl Future<Output = ()>,
    ) -> Result<(), ClientError> {
        let on_note = |notified: HookNotifiedParams| on_notice(&notified.notice);
        self.stream::<_, _, Value>(methods::HOOK_WATCH, &json!({}), on_note, cancel).await.map(drop)
    }
}
