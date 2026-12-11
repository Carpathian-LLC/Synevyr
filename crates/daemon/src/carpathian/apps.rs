//! Remote connect's part of the Synevyr API: registering this computer as an app, telling
//! Carpathian its protocol after an update, removing it, and the Carpathian AI key. Every
//! request carries remote connect's own access token.

use reqwest::{RequestBuilder, Response};
use serde::{Deserialize, Serialize};

use super::{Carpathian, CarpathianError, Organization, REQUEST_LIMIT, emptied, json_of};
use crate::secrets::Secret;

/// The body of `POST /apps`: this computer's name, protocol and public keys.
#[derive(Debug, Clone, Serialize)]
pub struct NewApp {
    /// The computer's name, as the person reads it on carpathian.ai.
    pub name: String,
    /// The local protocol version the computer serves, such as `2.1`.
    pub protocol: String,
    /// The public half of its sealing key, base64url.
    pub box_key: String,
    /// The public half of its signing key, base64url.
    pub sign_key: String,
}

/// What `POST /apps` answered.
#[derive(Debug, Clone, Deserialize)]
pub struct Registered {
    /// The id envelopes address this computer by.
    pub app_id: String,
    /// The organization it joined.
    pub organization: Organization,
}

/// What `POST /ai-key` answered: a key for Carpathian's AI service and where it's served.
#[derive(Debug)]
pub struct AiKey {
    /// The key, kept in the keychain only.
    pub api_key: Secret,
    /// The address of the OpenAI-compatible API it opens.
    pub base_url: String,
}

/// `POST /ai-key` as it arrives.
#[derive(Deserialize)]
struct Issued {
    api_key: String,
    base_url: String,
}

impl Carpathian {
    /// Registers this computer with the organization remote connect signed in for.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::Unauthorized`] on a 401, Carpathian's refusal, or when it
    /// can't be reached.
    pub async fn register(
        &self,
        access: &Secret,
        app: &NewApp,
    ) -> Result<Registered, CarpathianError> {
        let request = self.http.post(self.issuer.api("apps")).json(app);
        json_of(bearing(request, access).await?).await
    }

    /// Tells Carpathian the protocol this computer serves now.
    ///
    /// # Errors
    ///
    /// Fails as [`Self::register`] does.
    pub async fn report_protocol(
        &self,
        access: &Secret,
        protocol: &str,
    ) -> Result<(), CarpathianError> {
        let body = serde_json::json!({ "protocol": protocol });
        let request = self.http.patch(self.issuer.api("apps/self")).json(&body);
        json_of::<serde_json::Value>(bearing(request, access).await?).await.map(drop)
    }

    /// Removes this computer from the organization.
    ///
    /// # Errors
    ///
    /// Fails as [`Self::register`] does.
    pub async fn remove_app(&self, access: &Secret) -> Result<(), CarpathianError> {
        emptied(bearing(self.http.delete(self.issuer.api("apps/self")), access).await?).await
    }

    /// A new key for Carpathian's AI service, which revokes the one before it.
    ///
    /// # Errors
    ///
    /// Fails with Carpathian's `ai_not_active` refusal when the organization has no AI plan,
    /// and as [`Self::register`] does.
    pub async fn ai_key(&self, access: &Secret) -> Result<AiKey, CarpathianError> {
        let request = self.http.post(self.issuer.api("ai-key"));
        let Issued { api_key, base_url } = json_of(bearing(request, access).await?).await?;
        Ok(AiKey { api_key: Secret::new(api_key), base_url })
    }

    /// Revokes the AI key, so it stops working.
    ///
    /// # Errors
    ///
    /// Fails as [`Self::register`] does.
    pub async fn drop_ai_key(&self, access: &Secret) -> Result<(), CarpathianError> {
        emptied(bearing(self.http.delete(self.issuer.api("ai-key")), access).await?).await
    }
}

/// Sends `request` with `access` as its Bearer token.
async fn bearing(request: RequestBuilder, access: &Secret) -> Result<Response, CarpathianError> {
    let request = request.bearer_auth(access.expose()).timeout(REQUEST_LIMIT);
    request.send().await.map_err(CarpathianError::from_http)
}
