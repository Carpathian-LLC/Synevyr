//! Keeping a sign-in going: the access token, refreshed before it expires, the refresh token
//! in the keychain, and dropping all of it when the sign-in ends.

use tokio::time::Instant;

use super::{Access, Account, EXPIRY_MARGIN, REFRESH, Session};
use crate::access::{Ladder, fresh};
use crate::carpathian::CarpathianError;
use crate::context::lock;
use crate::integration_secrets::blocking;
use crate::secrets::Secret;

impl Account {
    /// An access token with more than [`EXPIRY_MARGIN`] left, refreshed when the one held
    /// isn't. The new refresh token reaches the keychain before the new access token is used.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::SignedOut`] without a kept sign-in or when Carpathian
    /// ended it, which also drops it here, and when Carpathian can't be reached.
    pub(super) async fn access_token(
        &self,
        session: &mut Session,
    ) -> Result<Secret, CarpathianError> {
        let now = Instant::now();
        let lasting =
            |access: &&Access| access.expires.saturating_duration_since(now) > EXPIRY_MARGIN;
        if let Some(access) = session.access.as_ref().filter(lasting) {
            return Ok(access.token.clone());
        }
        let Some(refresh) = self.stored().await? else {
            return Err(CarpathianError::SignedOut);
        };
        let metadata = match session.metadata.clone() {
            Some(metadata) => metadata,
            None => self.carpathian.discover().await?,
        };
        let refreshed = self.carpathian.refresh(&metadata, &refresh).await;
        session.metadata = Some(metadata);
        if refreshed.as_ref().is_err_and(|error| error.is("invalid_grant")) {
            self.end(session).await?;
            return Err(CarpathianError::SignedOut);
        }
        let tokens = refreshed?;
        if let Some(rotated) = tokens.refresh {
            self.keep(rotated).await?;
        }
        session.access = Some(Access { token: tokens.access.clone(), expires: tokens.expires });
        Ok(tokens.access)
    }

    /// The refresh token in the keychain, if a sign-in is kept.
    pub(super) async fn stored(&self) -> Result<Option<Secret>, CarpathianError> {
        let stored = blocking(&self.secrets, |keychain| keychain.get(REFRESH)).await;
        stored.map_err(|error| keychain_failed(&error))
    }

    /// Keeps `refresh` in the keychain, replacing the one there.
    pub(super) async fn keep(&self, refresh: Secret) -> Result<(), CarpathianError> {
        let kept = blocking(&self.secrets, move |keychain| keychain.set(REFRESH, &refresh)).await;
        kept.map_err(|error| keychain_failed(&error))
    }

    /// Ends the sign-in here: deletes the refresh token and drops the access token, the
    /// account and its entitlements.
    pub(super) async fn end(&self, session: &mut Session) -> Result<(), CarpathianError> {
        *session = Session::default();
        self.forget();
        let deleted = blocking(&self.secrets, |keychain| keychain.delete(REFRESH)).await;
        deleted.map_err(|error| keychain_failed(&error))
    }

    /// Revokes `refresh` when Carpathian lists a revocation endpoint. A sign-out finishes
    /// here whatever Carpathian says, so a failure is only logged.
    pub(super) async fn revoke(&self, session: &Session, refresh: &Secret) {
        let metadata = match session.metadata.clone() {
            Some(metadata) => Ok(metadata),
            None => self.carpathian.discover().await,
        };
        let endpoint = metadata.map(|metadata| metadata.revocation_endpoint);
        let revoked = match endpoint {
            Ok(Some(endpoint)) => self.carpathian.revoke(&endpoint, refresh).await,
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        if let Err(error) = revoked {
            tracing::warn!(%error, "Carpathian didn't confirm the sign-out");
        }
    }

    /// Drops the account and entitlements held in memory.
    pub(super) fn forget(&self) {
        let mut known = lock(&self.known);
        known.entitlements = None;
        known.fetched = None;
    }

    /// Keeps `ladder` as the levels Carpathian offers now.
    pub(super) fn know_levels(&self, ladder: Ladder) {
        let mut known = lock(&self.known);
        known.ladder = ladder;
        known.levels_fetched = Some(Instant::now());
    }

    /// Whether the entitlements held are younger than the maximum age.
    pub(super) fn entitlements_fresh(&self) -> bool {
        fresh(lock(&self.known).fetched, Instant::now())
    }
}

/// The keychain refused, or its thread stopped.
fn keychain_failed(error: &crate::integration_secrets::KeychainError) -> CarpathianError {
    CarpathianError::Local(format!("Synevyr couldn't keep the Carpathian sign-in: {error}"))
}
