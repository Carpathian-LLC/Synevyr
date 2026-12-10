//! Discovery (RFC 8414): the document where Carpathian lists its sign-in endpoints, read
//! before each sign-in and checked before Synevyr trusts any address in it.

use reqwest::Url;
use serde::Deserialize;

use super::{Carpathian, CarpathianError, Issuer, REQUEST_LIMIT, S256, allowed, json_of};

/// Carpathian's authorization server metadata, as far as Synevyr reads it.
#[derive(Debug, Clone, Deserialize)]
pub struct Metadata {
    /// The issuer the document speaks for.
    pub issuer: String,
    /// Where the browser goes to sign in.
    pub authorization_endpoint: String,
    /// Where codes and refresh tokens are traded for tokens.
    pub token_endpoint: String,
    /// Where sign-out revokes the refresh token, when Carpathian lists one.
    #[serde(default)]
    pub revocation_endpoint: Option<String>,
    /// The PKCE methods Carpathian accepts.
    #[serde(default)]
    pub code_challenge_methods_supported: Vec<String>,
    /// Whether the redirect carries `iss` (RFC 9207), which Synevyr then checks.
    #[serde(default)]
    pub authorization_response_iss_parameter_supported: bool,
}

impl Carpathian {
    /// The issuer's discovery document, checked.
    ///
    /// # Errors
    ///
    /// Fails when Carpathian can't be reached, or the document names another issuer, doesn't
    /// accept S256, or lists an endpoint that isn't `https`.
    pub async fn discover(&self) -> Result<Metadata, CarpathianError> {
        let address = format!("{}/.well-known/oauth-authorization-server", self.issuer.as_str());
        let request = self.http.get(address).timeout(REQUEST_LIMIT);
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        let metadata: Metadata = json_of(response).await?;
        metadata.checked(&self.issuer)
    }
}

impl Metadata {
    /// The document, when it's one Synevyr can trust for `issuer`.
    pub(super) fn checked(self, issuer: &Issuer) -> Result<Self, CarpathianError> {
        if self.issuer != issuer.as_str() {
            return Err(unexpected("the discovery document names another issuer"));
        }
        if !self.code_challenge_methods_supported.iter().any(|method| method == S256) {
            return Err(unexpected("the discovery document doesn't accept PKCE with S256"));
        }
        let listed = [&self.authorization_endpoint, &self.token_endpoint];
        for endpoint in listed.into_iter().chain(&self.revocation_endpoint) {
            let url = Url::parse(endpoint).map_err(|_| unexpected("an endpoint isn't a URL"))?;
            if !allowed(&url) {
                return Err(unexpected("an endpoint isn't https"));
            }
        }
        Ok(self)
    }
}

/// An [`CarpathianError::Unexpected`] saying `what`.
fn unexpected(what: &str) -> CarpathianError {
    CarpathianError::Unexpected(what.to_owned())
}
