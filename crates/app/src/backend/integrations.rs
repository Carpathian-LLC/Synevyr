//! Integrations: the MCP servers a person connects so their tools join Synevyr's.

use synevyr_client::ClientError;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{AddIntegrationParams, IntegrationInfo, IntegrationStage};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Every integration with its tools.
    pub async fn integrations(&self) -> Result<Vec<IntegrationInfo>, CommandError> {
        Ok(self.client().await?.integrations().await?.integrations)
    }

    /// Prepares the params `params` resolves to, then connects the server they name, handing
    /// each stage to `on_stage` as it starts, until it's kept or [`Self::cancel`] is called with
    /// the same `request`. The stop is listened for first, so a cancel sent while the params
    /// are prepared ends the add at once, before the daemon hears of it or starts a program.
    pub async fn add_integration(
        &self,
        request: String,
        params: impl Future<Output = Result<AddIntegrationParams, ClientError>>,
        on_stage: impl FnMut(IntegrationStage),
    ) -> Result<IntegrationInfo, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let added = {
            let mut stopped = std::pin::pin!(stopped);
            let prepared = tokio::select! {
                biased;
                () = &mut stopped => None,
                params = params => Some(params),
            };
            match prepared {
                Some(Ok(params)) => {
                    client.add_integration(&params, on_stage, stopped).await.map_err(Into::into)
                }
                Some(Err(error)) => Err(error.into()),
                None => Err(CommandError {
                    code: ErrorCode::CANCELLED.0,
                    message: "Cancelled before it was sent.".to_owned(),
                    field: None,
                }),
            }
        };
        self.forget_stream(&request);
        added
    }

    /// Connects to the integration `name`'s server afresh and takes the tools it offers now,
    /// handing each stage to `on_stage`, until it's done or [`Self::cancel`] is called with the
    /// same `request`, which keeps the tools it had.
    pub async fn refresh_integration(
        &self,
        request: String,
        name: &str,
        on_stage: impl FnMut(IntegrationStage),
    ) -> Result<IntegrationInfo, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let refreshed = client.refresh_integration(name, on_stage, stopped).await;
        self.forget_stream(&request);
        Ok(refreshed?)
    }

    /// Disconnects an integration no saved playbook offers a tool of, and deletes its tools.
    pub async fn remove_integration(&self, name: &str) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_integration(name).await?)
    }
}
