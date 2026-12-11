//! A Carpathian sign-in kept going: the access token, refreshed before it expires, and the
//! refresh token in the keychain under its own entry. The account and remote connect each
//! hold one, for their own scope, so either can end without touching the other.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::MutexGuard;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::carpathian::{Carpathian, CarpathianError, Metadata, Organization, SignedIn};
use crate::integration_secrets::blocking;
use crate::secrets::{Secret, SecretStore};

/// How close to its expiry an access token is refreshed before it's used.
const EXPIRY_MARGIN: Duration = Duration::from_secs(30);

/// One sign-in, for one scope, with its refresh token under one keychain entry.
pub struct Login {
    carpathian: Carpathian,
    secrets: Arc<dyn SecretStore>,
    entry: &'static str,
    scope: &'static str,
    /// The access token and the discovery document, held across a refresh so only one runs
    /// at a time: Carpathian spends a refresh token on first use.
    session: tokio::sync::Mutex<Session>,
}

/// What a signed-in daemon holds to call Carpathian.
#[derive(Default)]
pub struct Session {
    access: Option<Access>,
    metadata: Option<Metadata>,
}

/// An access token and when it expires.
struct Access {
    token: Secret,
    expires: Instant,
}

impl Session {
    /// Drops the access token, so the next call refreshes it. For a refusal that isn't an
    /// HTTP 401, such as the relay's close code 4001.
    pub fn expire(&mut self) {
        self.access = None;
    }
}

impl Login {
    /// A sign-in for `scope` through `carpathian`, keeping its refresh token in `secrets`
    /// under `entry`.
    #[must_use]
    pub fn new(
        carpathian: Carpathian,
        secrets: Arc<dyn SecretStore>,
        entry: &'static str,
        scope: &'static str,
    ) -> Self {
        Self { carpathian, secrets, entry, scope, session: tokio::sync::Mutex::default() }
    }

    /// The Carpathian client this sign-in talks to.
    #[must_use]
    pub const fn carpathian(&self) -> &Carpathian {
        &self.carpathian
    }

    /// The session, held until the guard drops so only one refresh runs at a time.
    pub async fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().await
    }

    /// Signs in through the browser, handing the address to open to `show`, and keeps the
    /// refresh token. Answers with the organization Carpathian chose, if it named one.
    ///
    /// # Errors
    ///
    /// Fails as the sign-in does, without a refresh token, or when the keychain refuses.
    pub async fn sign_in(
        &self,
        show: impl FnOnce(String) + Send,
        cancel: &CancellationToken,
    ) -> Result<Option<Organization>, CarpathianError> {
        let SignedIn { metadata, tokens } =
            self.carpathian.sign_in(self.scope, show, cancel).await?;
        let refresh = tokens.refresh.ok_or_else(|| {
            CarpathianError::Unexpected("the sign-in came without a refresh token".to_owned())
        })?;
        let mut session = self.session.lock().await;
        self.keep(refresh).await?;
        session.access = Some(Access { token: tokens.access, expires: tokens.expires });
        session.metadata = Some(metadata);
        Ok(tokens.organization)
    }

    /// Signs out: revokes the refresh token when Carpathian lists where, as a best effort,
    /// then deletes it and drops the access token.
    ///
    /// # Errors
    ///
    /// Fails when the keychain can't be read or the entry can't be deleted.
    pub async fn sign_out(&self) -> Result<(), CarpathianError> {
        let mut session = self.session.lock().await;
        if let Some(refresh) = self.stored().await? {
            self.revoke(&session, &refresh).await;
        }
        self.end(&mut session).await
    }

    /// The refresh token in the keychain, if a sign-in is kept.
    ///
    /// # Errors
    ///
    /// Fails when the keychain can't be read.
    pub async fn stored(&self) -> Result<Option<Secret>, CarpathianError> {
        let entry = self.entry;
        let stored = blocking(&self.secrets, move |keychain| keychain.get(entry)).await;
        stored.map_err(|error| keychain_failed(&error))
    }

    /// Runs `call` with the access token, and once more with a refreshed one after a 401.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::SignedOut`] without a kept sign-in or when Carpathian
    /// ended it, and with what `call` fails with.
    pub async fn authorized<T, F, R>(
        &self,
        session: &mut Session,
        call: F,
    ) -> Result<T, CarpathianError>
    where
        F: Fn(Secret) -> R,
        R: Future<Output = Result<T, CarpathianError>>,
    {
        let first = call(self.access_token(session).await?).await;
        if !matches!(first, Err(CarpathianError::Unauthorized)) {
            return first;
        }
        session.access = None;
        call(self.access_token(session).await?).await
    }

    /// An access token with more than [`EXPIRY_MARGIN`] left, refreshed when the one held
    /// isn't. The new refresh token reaches the keychain before the new access token is used.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::SignedOut`] without a kept sign-in or when Carpathian
    /// ended it, which also drops it here, and when Carpathian can't be reached.
    pub async fn access_token(&self, session: &mut Session) -> Result<Secret, CarpathianError> {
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

    /// Ends the sign-in here: deletes the refresh token and drops the access token.
    ///
    /// # Errors
    ///
    /// Fails when the keychain entry can't be deleted.
    pub async fn end(&self, session: &mut Session) -> Result<(), CarpathianError> {
        *session = Session::default();
        let entry = self.entry;
        let deleted = blocking(&self.secrets, move |keychain| keychain.delete(entry)).await;
        deleted.map_err(|error| keychain_failed(&error))
    }

    /// Keeps `refresh` in the keychain, replacing the one there.
    async fn keep(&self, refresh: Secret) -> Result<(), CarpathianError> {
        let entry = self.entry;
        let kept = blocking(&self.secrets, move |keychain| keychain.set(entry, &refresh)).await;
        kept.map_err(|error| keychain_failed(&error))
    }

    /// Revokes `refresh` when Carpathian lists a revocation endpoint. A sign-out finishes
    /// here whatever Carpathian says, so a failure is only logged.
    async fn revoke(&self, session: &Session, refresh: &Secret) {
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
}

/// The keychain refused, or its thread stopped.
fn keychain_failed(error: &crate::integration_secrets::KeychainError) -> CarpathianError {
    CarpathianError::Local(format!("Synevyr couldn't keep the Carpathian sign-in: {error}"))
}
