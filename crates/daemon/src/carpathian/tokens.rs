//! The token endpoint and revocation: trading a code or a refresh token for tokens, and
//! ending a sign-in (RFC 7009). Every token travels in a form body over TLS, never in an
//! address.

use std::time::Duration;

use serde::Deserialize;
use tokio::time::Instant;

use super::{CLIENT_ID, Carpathian, CarpathianError, Metadata, REQUEST_LIMIT, json_of};
use crate::secrets::Secret;

/// The only token type Synevyr accepts.
const BEARER: &str = "Bearer";

/// What the token endpoint granted.
#[derive(Debug)]
pub struct Tokens {
    /// The access token, kept in memory only.
    pub access: Secret,
    /// When the access token expires.
    pub expires: Instant,
    /// The new refresh token, when Carpathian sent one.
    pub refresh: Option<Secret>,
}

/// The token endpoint's answer.
#[derive(Deserialize)]
struct Granted {
    access_token: String,
    token_type: String,
    expires_in: u64,
    #[serde(default)]
    refresh_token: Option<String>,
}

/// The code a sign-in's redirect brought back, with what ties it to that sign-in.
pub struct CodeGrant<'a> {
    /// The authorization code.
    pub code: &'a Secret,
    /// The PKCE code verifier.
    pub verifier: &'a Secret,
    /// The redirect URI, the same string the authorization request carried.
    pub redirect_uri: &'a str,
}

impl Carpathian {
    /// Trades the code `granted` for tokens.
    ///
    /// # Errors
    ///
    /// Fails when Carpathian can't be reached, refuses the code, or answers with a token type
    /// other than Bearer.
    pub async fn exchange(
        &self,
        metadata: &Metadata,
        granted: &CodeGrant<'_>,
    ) -> Result<Tokens, CarpathianError> {
        let resource = self.issuer.resource();
        let form = [
            ("grant_type", "authorization_code"),
            ("code", granted.code.expose()),
            ("redirect_uri", granted.redirect_uri),
            ("client_id", CLIENT_ID),
            ("code_verifier", granted.verifier.expose()),
            ("resource", &resource),
        ];
        self.tokens(&metadata.token_endpoint, &form).await
    }

    /// Trades `refresh` for new tokens. Carpathian spends `refresh` and sends a new one.
    ///
    /// # Errors
    ///
    /// Fails as [`Self::exchange`] does, and with `invalid_grant` when the sign-in is over.
    pub async fn refresh(
        &self,
        metadata: &Metadata,
        refresh: &Secret,
    ) -> Result<Tokens, CarpathianError> {
        let resource = self.issuer.resource();
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.expose()),
            ("client_id", CLIENT_ID),
            ("resource", &resource),
        ];
        self.tokens(&metadata.token_endpoint, &form).await
    }

    /// Revokes `refresh` and every access token it issued.
    ///
    /// # Errors
    ///
    /// Fails when Carpathian can't be reached or refuses.
    pub async fn revoke(&self, endpoint: &str, refresh: &Secret) -> Result<(), CarpathianError> {
        let form = [
            ("token", refresh.expose()),
            ("token_type_hint", "refresh_token"),
            ("client_id", CLIENT_ID),
        ];
        let request = self.http.post(endpoint).form(&form).timeout(REQUEST_LIMIT);
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        if response.status().is_success() {
            return Ok(());
        }
        json_of::<serde_json::Value>(response).await.map(|_| ())
    }

    /// Posts `form` to the token endpoint at `endpoint`.
    async fn tokens(
        &self,
        endpoint: &str,
        form: &[(&str, &str)],
    ) -> Result<Tokens, CarpathianError> {
        let request = self.http.post(endpoint).form(form).timeout(REQUEST_LIMIT);
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        let granted: Granted = json_of(response).await?;
        if !granted.token_type.eq_ignore_ascii_case(BEARER) {
            return Err(CarpathianError::Unexpected("the token isn't a Bearer token".to_owned()));
        }
        let now = Instant::now();
        Ok(Tokens {
            access: Secret::new(granted.access_token),
            expires: now.checked_add(Duration::from_secs(granted.expires_in)).unwrap_or(now),
            refresh: granted.refresh_token.map(Secret::new),
        })
    }
}
