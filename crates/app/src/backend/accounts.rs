//! The Carpathian account: signing in and out, and the access levels a person holds or
//! applies for. The daemon holds every token; none reaches the app.

use synevyr_protocol::methods::{AccessResult, AccountInfo, AccountResult, ApplyParams, LevelInfo};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Whether a Carpathian account is signed in, and whose.
    pub async fn account_status(&self) -> Result<AccountResult, CommandError> {
        Ok(self.client().await?.account_status().await?)
    }

    /// Signs in to Carpathian. `on_url` gets the page to open in the browser; the window's
    /// Stop for `request`, or `abandon` resolving, cancels the sign-in.
    pub async fn sign_in(
        &self,
        request: String,
        on_url: impl FnMut(String),
        abandon: impl Future<Output = ()>,
    ) -> Result<AccountInfo, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let cancel = async {
            tokio::select! {
                () = stopped => {}
                () = abandon => {}
            }
        };
        let signed_in = client.sign_in(on_url, cancel).await;
        self.forget_stream(&request);
        Ok(signed_in?)
    }

    /// Signs out, and ends the sign-in at Carpathian when it can be reached.
    pub async fn sign_out(&self) -> Result<(), CommandError> {
        Ok(self.client().await?.sign_out().await?)
    }

    /// Every access level, with where the person stands on each.
    pub async fn access(&self) -> Result<AccessResult, CommandError> {
        Ok(self.client().await?.access().await?)
    }

    /// Applies for the level `params` names.
    pub async fn apply_for_level(&self, params: &ApplyParams) -> Result<LevelInfo, CommandError> {
        Ok(self.client().await?.apply_for_level(params).await?)
    }
}
