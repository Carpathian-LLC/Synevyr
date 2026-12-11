//! A sign-in from start to tokens: discovery, the PKCE verifier and `state`, the
//! authorization URL the browser opens, the loopback redirect, and the exchange.

use std::time::Duration;

use reqwest::Url;
use tokio_util::sync::CancellationToken;

use super::tokens::CodeGrant;
use super::{
    CLIENT_ID, Carpathian, CarpathianError, Metadata, Redirect, S256, SERVICE, Tokens, challenge,
    random_token,
};
use crate::secrets::Secret;

/// How long the person has to finish signing in once the browser opens.
pub const SIGN_IN_LIMIT: Duration = Duration::from_mins(5);

/// A finished sign-in.
#[derive(Debug)]
pub struct SignedIn {
    /// The discovery document it used, kept for refreshes and sign-out.
    pub metadata: Metadata,
    /// The tokens it was granted.
    pub tokens: Tokens,
}

/// What an authorization request carries besides the client and the scope.
struct Request<'a> {
    scope: &'a str,
    redirect_uri: &'a str,
    state: &'a str,
    challenge: &'a str,
}

impl Carpathian {
    /// Signs in for `scope`: hands the authorization URL to `show`, which sends it to the app,
    /// then waits up to [`SIGN_IN_LIMIT`] for the redirect and trades its code for tokens.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::Cancelled`] when `cancel` fires, and when Carpathian
    /// can't be reached, the person declines, the time runs out, or the exchange is refused.
    pub async fn sign_in(
        &self,
        scope: &str,
        show: impl FnOnce(String) + Send,
        cancel: &CancellationToken,
    ) -> Result<SignedIn, CarpathianError> {
        tokio::select! {
            () = cancel.cancelled() => Err(CarpathianError::Cancelled),
            signed = self.signing_in(scope, show) => signed,
        }
    }

    /// [`Self::sign_in`] without the cancellation.
    async fn signing_in(
        &self,
        scope: &str,
        show: impl FnOnce(String),
    ) -> Result<SignedIn, CarpathianError> {
        let metadata = self.discover().await?;
        let verifier = Secret::new(random_token()?);
        let state = random_token()?;
        let redirect = Redirect::bind().await?;
        let redirect_uri = redirect.uri().to_owned();
        let challenge = challenge(verifier.expose());
        let request =
            Request { scope, redirect_uri: &redirect_uri, state: &state, challenge: &challenge };
        show(self.authorization_url(&metadata, &request)?);
        let issuer = metadata.authorization_response_iss_parameter_supported;
        let issuer = issuer.then_some(self.issuer.as_str());
        let waited = tokio::time::timeout(SIGN_IN_LIMIT, redirect.code(&state, issuer)).await;
        let code = waited.map_err(|_| {
            CarpathianError::SignIn("The sign-in wasn't finished in time. Try again.".to_owned())
        })??;
        let code = CodeGrant { code: &code, verifier: &verifier, redirect_uri: &redirect_uri };
        let tokens = self.exchange(&metadata, &code).await?;
        Ok(SignedIn { metadata, tokens })
    }

    /// The address the browser opens to sign in.
    fn authorization_url(
        &self,
        metadata: &Metadata,
        request: &Request<'_>,
    ) -> Result<String, CarpathianError> {
        let endpoint = &metadata.authorization_endpoint;
        let mut url = Url::parse(endpoint).map_err(|_| {
            CarpathianError::Unexpected("the authorization endpoint isn't a URL".to_owned())
        })?;
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", CLIENT_ID)
            .append_pair("redirect_uri", request.redirect_uri)
            .append_pair("scope", request.scope)
            .append_pair("state", request.state)
            .append_pair("code_challenge", request.challenge)
            .append_pair("code_challenge_method", S256)
            .append_pair("resource", &self.issuer.resource())
            .append_pair("service", SERVICE);
        Ok(url.into())
    }
}
