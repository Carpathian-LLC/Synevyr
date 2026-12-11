//! The Carpathian account and access levels: signing in through the system browser, seeing
//! the levels, applying for one, and the download of the playbooks and skills Carpathian sends.

use std::future::Future;

use serde_json::json;
use synevyr_protocol::methods::{
    self, AccessResult, AccountInfo, AccountResult, ApplyParams, ContentStatus, LevelInfo,
    SignInProgressParams,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Who's signed in to Carpathian.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks or the daemon can't read the keychain.
    pub async fn account_status(&mut self) -> Result<AccountResult, ClientError> {
        self.call(methods::ACCOUNT_STATUS, &json!({})).await
    }

    /// Signs in to Carpathian, handing the address the system browser opens to `on_url`, then
    /// waiting for the person to finish there. When `cancel` resolves first, the daemon is told
    /// to stop waiting.
    ///
    /// # Errors
    ///
    /// Fails with `SIGN_IN_FAILED` when the person declines or the time runs out,
    /// `CARPATHIAN_UNREACHABLE`, or `CANCELLED`.
    pub async fn sign_in(
        &mut self,
        mut on_url: impl FnMut(String),
        cancel: impl Future<Output = ()>,
    ) -> Result<AccountInfo, ClientError> {
        let on_note = |note: SignInProgressParams| on_url(note.url);
        self.stream(methods::ACCOUNT_SIGN_IN, &json!({}), on_note, cancel).await
    }

    /// Signs out of Carpathian.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks or the daemon can't delete the keychain entry.
    pub async fn sign_out(&mut self) -> Result<(), ClientError> {
        self.call::<_, serde_json::Value>(methods::ACCOUNT_SIGN_OUT, &json!({})).await.map(drop)
    }

    /// Every access level, lowest rank first, with where the person stands in each.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks or the daemon can't read the keychain.
    pub async fn access(&mut self) -> Result<AccessResult, ClientError> {
        self.call(methods::ACCESS_LIST, &json!({})).await
    }

    /// Sends the application `params` to Carpathian and returns the level, now pending.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` at the field to fix, `LEVEL_NOT_FOUND`, `NOT_SIGNED_IN`,
    /// `APPLICATION_REFUSED` with Carpathian's reason, or `CARPATHIAN_UNREACHABLE`.
    pub async fn apply_for_level(
        &mut self,
        params: &ApplyParams,
    ) -> Result<LevelInfo, ClientError> {
        self.call(methods::ACCESS_APPLY, params).await
    }

    /// Where the download of the playbooks and skills Carpathian sends stands.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn content_status(&mut self) -> Result<ContentStatus, ClientError> {
        self.call(methods::CONTENT_STATUS, &json!({})).await
    }

    /// Starts a download of the playbooks and skills Carpathian sends, unless one is running,
    /// and answers at once with where it stands.
    ///
    /// # Errors
    ///
    /// Fails with `NOT_SIGNED_IN` without a sign-in, or when the connection breaks.
    pub async fn refresh_content(&mut self) -> Result<ContentStatus, ClientError> {
        self.call(methods::CONTENT_REFRESH, &json!({})).await
    }
}
