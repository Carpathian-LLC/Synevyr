//! Carpathian's models in the model list: the organization's AI key, kept as a provider so
//! its models list, run and log as any other provider's do.

use synevyr_protocol::methods::{AddProviderParams, ConnectResult};
use synevyr_protocol::{ErrorCode, RpcError};

use super::switch;
use crate::account_admin::failed;
use crate::carpathian::CarpathianError;
use crate::context::{Call, Shared};
use crate::provider_admin;

/// The catalog entry Carpathian's models are added under.
const CATALOG: &str = "carpathian";
/// The provider name Carpathian's models list under. It differs from the catalog entry so a
/// Carpathian provider the person added with a key of their own is never touched.
pub const PROVIDER: &str = "carpathian-connect";

/// Turns Carpathian's models on or off. On, it asks Carpathian for the organization's AI key
/// and adds the models it lists. Off, it deletes the key in Carpathian and drops the models.
///
/// # Errors
///
/// Fails with `CONNECT_OFF` while remote connect is off, `AI_NOT_ACTIVE` when the
/// organization has no AI plan, `AI_KEY_NOT_ALLOWED` when the person may not create AI keys
/// in it, as `provider.add` does when the models can't be read, and
/// when Carpathian can't be reached or the store refuses.
pub async fn set_models(call: &Call, on: bool) -> Result<ConnectResult, RpcError> {
    let shared = &call.shared;
    switch::on(shared).await?;
    drop_provider(shared).await?;
    shared.store.set_connect_models(false).await?;
    if on {
        let carpathian = shared.connect.login.carpathian();
        let asked =
            shared.connect.authorized(|token| async move { carpathian.ai_key(&token).await });
        let key = asked.await.map_err(|error| not_active(&error))?;
        let params = AddProviderParams {
            catalog: CATALOG.to_owned(),
            name: Some(PROVIDER.to_owned()),
            base_url: Some(key.base_url),
            api_key: Some(key.api_key.expose().to_owned()),
        };
        if let Err(error) = provider_admin::add(call, params).await {
            drop_key(shared).await;
            return Err(error);
        }
        shared.store.set_connect_models(true).await?;
    } else {
        drop_key(shared).await;
    }
    switch::status(shared).await
}

/// Reads Carpathian's models again, as each start does. A failure keeps the last list.
pub(super) async fn refresh(shared: &Shared) {
    if let Err(error) = provider_admin::reread(shared, PROVIDER).await {
        tracing::warn!(error = %error.message, "Carpathian's models couldn't be read again");
    }
}

/// Drops Carpathian's models and the key they ran with, if they were added.
///
/// # Errors
///
/// Fails when the store or keychain refuses.
pub(super) async fn drop_provider(shared: &Shared) -> Result<(), RpcError> {
    provider_admin::disconnect(shared, PROVIDER).await.map(drop)
}

/// Deletes the organization's AI key in Carpathian, as a best effort.
async fn drop_key(shared: &Shared) {
    let carpathian = shared.connect.login.carpathian();
    let dropped =
        shared.connect.authorized(|token| async move { carpathian.drop_ai_key(&token).await });
    if let Err(error) = dropped.await {
        tracing::warn!(%error, "Carpathian didn't confirm it deleted the AI key");
    }
}

/// `error` from asking for the AI key, with Carpathian's `ai_not_active` and
/// `access_denied` named.
fn not_active(error: &CarpathianError) -> RpcError {
    if error.is("ai_not_active") {
        let why = "Your organization has no Carpathian AI plan. Turn one on in Carpathian first.";
        return RpcError::new(ErrorCode::AI_NOT_ACTIVE, why);
    }
    if error.is("access_denied") {
        let why = "You need permission to create AI keys in Carpathian. Ask an organization admin.";
        return RpcError::new(ErrorCode::AI_KEY_NOT_ALLOWED, why);
    }
    failed(error)
}
