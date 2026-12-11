//! The Carpathian account: signing in and out, the access levels a person holds or applies
//! for, remote connect, and the download of Carpathian's playbooks and skills. The daemon
//! holds every token and key; none reaches the app.

use synevyr_protocol::methods::{
    AccessResult, AccountInfo, AccountResult, ApplyParams, ConnectResult, ContentStatus, LevelInfo,
};

use synevyr_client::Client;

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Turns remote connect on with a second sign-in. `on_url` gets the page to open in the
    /// browser; the window's Stop for `request`, or `abandon` resolving, cancels it.
    pub async fn connect_turn_on(
        &self,
        request: String,
        on_url: impl FnMut(String),
        abandon: impl Future<Output = ()>,
    ) -> Result<ConnectResult, CommandError> {
        let (mut client, cancel) = self.signing_in(&request, abandon).await?;
        let turned_on = client.connect_turn_on(on_url, cancel).await;
        self.forget_stream(&request);
        Ok(turned_on?)
    }

    /// Where remote connect stands.
    pub async fn connect_status(&self) -> Result<ConnectResult, CommandError> {
        Ok(self.client().await?.connect_status().await?)
    }

    /// Turns remote connect off and forgets every paired browser.
    pub async fn connect_turn_off(&self) -> Result<ConnectResult, CommandError> {
        Ok(self.client().await?.connect_turn_off().await?)
    }

    /// Pairs the browser asking as `pairing_id`, or turns it away.
    pub async fn connect_pair_decide(
        &self,
        pairing_id: &str,
        accept: bool,
    ) -> Result<ConnectResult, CommandError> {
        Ok(self.client().await?.connect_pair_decide(pairing_id, accept).await?)
    }

    /// Forgets the paired browser `peer`.
    pub async fn connect_unpair(&self, peer: &str) -> Result<ConnectResult, CommandError> {
        Ok(self.client().await?.connect_unpair(peer).await?)
    }

    /// Adds Carpathian's models to the model list, or takes them out.
    pub async fn connect_models(&self, on: bool) -> Result<ConnectResult, CommandError> {
        Ok(self.client().await?.connect_models(on).await?)
    }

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
        let (mut client, cancel) = self.signing_in(&request, abandon).await?;
        let signed_in = client.sign_in(on_url, cancel).await;
        self.forget_stream(&request);
        Ok(signed_in?)
    }

    /// A connection for a sign-in through the browser, and the future that cancels it: the
    /// window's Stop for `request`, or `abandon` resolving.
    async fn signing_in<A: Future<Output = ()>>(
        &self,
        request: &str,
        abandon: A,
    ) -> Result<(Client, impl Future<Output = ()> + use<A>), CommandError> {
        let (client, stopped) = self.connect_stoppable(request).await?;
        let cancel = async move {
            tokio::select! {
                () = stopped => {}
                () = abandon => {}
            }
        };
        Ok((client, cancel))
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

    /// Where the download of the playbooks and skills Carpathian sends stands.
    pub async fn content_status(&self) -> Result<ContentStatus, CommandError> {
        Ok(self.client().await?.content_status().await?)
    }

    /// Starts a download of them now, unless one is running, and answers with where it stands.
    pub async fn refresh_content(&self) -> Result<ContentStatus, CommandError> {
        Ok(self.client().await?.refresh_content().await?)
    }
}
