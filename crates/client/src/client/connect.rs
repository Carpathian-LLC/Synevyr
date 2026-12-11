//! Carpathian remote connect: turning it on and off, pairing browsers, and Carpathian's
//! models.

use std::future::Future;

use serde_json::json;
use synevyr_protocol::methods::{
    self, ConnectModelsParams, ConnectResult, PairDecideParams, SignInProgressParams, UnpairParams,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Where remote connect stands, with the pairings waiting and the paired browsers.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks or the daemon can't read its store.
    pub async fn connect_status(&mut self) -> Result<ConnectResult, ClientError> {
        self.call(methods::CONNECT_STATUS, &json!({})).await
    }

    /// Turns remote connect on, handing the sign-in address the system browser opens to
    /// `on_url`. When `cancel` resolves first, the daemon is told to stop waiting.
    ///
    /// # Errors
    ///
    /// Fails with `SIGN_IN_FAILED` when the person declines, `CARPATHIAN_UNREACHABLE`, or
    /// `CANCELLED`.
    pub async fn connect_turn_on(
        &mut self,
        mut on_url: impl FnMut(String),
        cancel: impl Future<Output = ()>,
    ) -> Result<ConnectResult, ClientError> {
        let on_note = |note: SignInProgressParams| on_url(note.url);
        self.stream(methods::CONNECT_TURN_ON, &json!({}), on_note, cancel).await
    }

    /// Turns remote connect off and forgets the paired browsers.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks or the daemon can't read its store.
    pub async fn connect_turn_off(&mut self) -> Result<ConnectResult, ClientError> {
        self.call(methods::CONNECT_TURN_OFF, &json!({})).await
    }

    /// Pairs with the browser in `pairing_id` when `accept`, or declines it.
    ///
    /// # Errors
    ///
    /// Fails with `CONNECT_OFF` or `PAIRING_NOT_FOUND`.
    pub async fn connect_pair_decide(
        &mut self,
        pairing_id: &str,
        accept: bool,
    ) -> Result<ConnectResult, ClientError> {
        let params = PairDecideParams { pairing_id: pairing_id.to_owned(), accept };
        self.call(methods::CONNECT_PAIR_DECIDE, &params).await
    }

    /// Forgets the paired browser `peer`.
    ///
    /// # Errors
    ///
    /// Fails with `CONNECT_OFF` or `PEER_NOT_FOUND`.
    pub async fn connect_unpair(&mut self, peer: &str) -> Result<ConnectResult, ClientError> {
        self.call(methods::CONNECT_UNPAIR, &UnpairParams { peer: peer.to_owned() }).await
    }

    /// Turns Carpathian's models on or off.
    ///
    /// # Errors
    ///
    /// Fails with `CONNECT_OFF`, `AI_NOT_ACTIVE`, or as `provider.add` does.
    pub async fn connect_models(&mut self, on: bool) -> Result<ConnectResult, ClientError> {
        self.call(methods::CONNECT_MODELS, &ConnectModelsParams { on }).await
    }
}
