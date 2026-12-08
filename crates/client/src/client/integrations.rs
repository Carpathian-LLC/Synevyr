//! Integrations: the MCP servers a person connects so their tools can join Synevyr's.

use std::future::Future;

use serde_json::json;
use synevyr_protocol::methods::{
    self, AddIntegrationParams, IntegrationInfo, IntegrationParams, IntegrationProgressParams,
    IntegrationStage, IntegrationsResult,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Every integration, with its tools.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn integrations(&mut self) -> Result<IntegrationsResult, ClientError> {
        self.call(methods::INTEGRATION_LIST, &json!({})).await
    }

    /// Connects the server `params` names and keeps it once its tools are listed, handing each
    /// stage to `on_stage` as it starts. When `cancel` resolves first, the daemon is told to
    /// stop, and nothing is kept.
    ///
    /// # Errors
    ///
    /// Fails with the daemon's reason when the integration can't be added, with
    /// [`synevyr_protocol::RpcError::field`] pointing at the param to fix when there is one.
    pub async fn add_integration(
        &mut self,
        params: &AddIntegrationParams,
        mut on_stage: impl FnMut(IntegrationStage),
        cancel: impl Future<Output = ()>,
    ) -> Result<IntegrationInfo, ClientError> {
        let on_note = |note: IntegrationProgressParams| on_stage(note.stage);
        self.stream(methods::INTEGRATION_ADD, params, on_note, cancel).await
    }

    /// Connects to the integration `name`'s server afresh and takes the tools it offers now,
    /// handing each stage to `on_stage` as it starts. When `cancel` resolves first, the daemon
    /// is told to stop, and the integration keeps the tools it had.
    ///
    /// # Errors
    ///
    /// Fails with `INTEGRATION_NOT_FOUND` when there's no such integration, or with the
    /// daemon's reason when its server can't be reached.
    pub async fn refresh_integration(
        &mut self,
        name: &str,
        mut on_stage: impl FnMut(IntegrationStage),
        cancel: impl Future<Output = ()>,
    ) -> Result<IntegrationInfo, ClientError> {
        let params = IntegrationParams { name: name.to_owned() };
        let on_note = |note: IntegrationProgressParams| on_stage(note.stage);
        self.stream(methods::INTEGRATION_REFRESH, &params, on_note, cancel).await
    }

    /// Disconnects the integration `name` and deletes its tools and secrets.
    ///
    /// # Errors
    ///
    /// Fails with `INTEGRATION_NOT_FOUND` when there's no such integration, or
    /// `INTEGRATION_IN_USE`, naming the playbooks, when a saved playbook offers one of its
    /// tools.
    pub async fn remove_integration(&mut self, name: &str) -> Result<(), ClientError> {
        let params = IntegrationParams { name: name.to_owned() };
        self.call::<_, serde_json::Value>(methods::INTEGRATION_REMOVE, &params).await.map(drop)
    }
}
