//! Turning remote connect on and off, where it stands, forgetting a paired browser, and
//! picking up where it was when the daemon starts.

use std::sync::Arc;

use synevyr_protocol::methods::{ConnectResult, PeerInfo};
use synevyr_protocol::version::CURRENT;
use synevyr_protocol::{ErrorCode, RpcError};

use super::keys::Keys;
use super::{KEYS, Live, models, pair, relay};
use crate::account_admin::{failed, sign_in_progress};
use crate::carpathian::{CarpathianError, NewApp, Registered};
use crate::context::{Call, Shared, internal, lock};
use crate::integration_secrets::blocking;
use crate::state::ConnectRow;

/// Where remote connect stands now.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn status(shared: &Shared) -> Result<ConnectResult, RpcError> {
    let Some(row) = shared.store.connect_row().await? else {
        let removed = lock(&shared.connect.live).removed;
        return Ok(ConnectResult { removed, ..ConnectResult::default() });
    };
    let peer = |peer: crate::state::PeerRow| PeerInfo {
        id: peer.peer_id,
        name: peer.name,
        paired_at: peer.paired_at,
    };
    let peers = shared.store.peers().await?.into_iter().map(peer).collect();
    let mut live = lock(&shared.connect.live);
    let pairings = pair::listed(&mut live.pairings);
    let organization = Some(row.organization_name);
    let (online, models) = (live.online, row.models);
    Ok(ConnectResult { on: true, organization, online, removed: false, models, peers, pairings })
}

/// Turns remote connect on: signs in for an organization, makes this computer's keys,
/// registers it and connects to the relay. Already on, it answers where it stands.
///
/// # Errors
///
/// Fails as the sign-in does, when Carpathian refuses the registration or can't be reached,
/// and when the keychain or store refuses. Nothing is left kept on a failure.
pub async fn turn_on(call: &Call) -> Result<ConnectResult, RpcError> {
    let shared = &call.shared;
    if shared.store.connect_row().await?.is_some() {
        return status(shared).await;
    }
    let login = &shared.connect.login;
    let organization = login.sign_in(sign_in_progress(call), &call.cancel).await;
    if organization.map_err(|error| failed(&error))?.is_none() {
        forget(shared).await;
        let why = CarpathianError::SignIn("Carpathian didn't say which organization".to_owned());
        return Err(failed(&why));
    }
    if let Err(error) = register(shared).await {
        forget(shared).await;
        return Err(error);
    }
    relay::start(shared);
    status(shared).await
}

/// Turns remote connect off. Removing the computer and its AI key in Carpathian and revoking
/// the sign-in are each a best effort; the cleanup here happens whatever Carpathian answers.
/// `removed` says Carpathian removed the computer, which the status then shows.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn turn_off(shared: &Shared, removed: bool) -> Result<ConnectResult, RpcError> {
    stop(shared);
    if shared.store.connect_row().await?.is_some() {
        let carpathian = shared.connect.login.carpathian();
        let left = shared.connect.authorized(|token| async move {
            let removed = carpathian.remove_app(&token).await;
            removed.and(carpathian.drop_ai_key(&token).await)
        });
        if let Err(error) = left.await {
            tracing::warn!(%error, "Carpathian didn't confirm it removed this computer");
        }
    }
    forget(shared).await;
    lock(&shared.connect.live).removed = removed;
    status(shared).await
}

/// Forgets the paired browser `peer`.
///
/// # Errors
///
/// Fails with `CONNECT_OFF` while remote connect is off, `PEER_NOT_FOUND` when no paired
/// browser has that id, and when the store refuses.
pub async fn unpair(shared: &Shared, peer: String) -> Result<ConnectResult, RpcError> {
    on(shared).await?;
    if !shared.store.remove_peer(peer).await? {
        return Err(RpcError::new(ErrorCode::PEER_NOT_FOUND, "No paired browser has that id."));
    }
    status(shared).await
}

/// Picks remote connect up where it was: reads the keys, connects to the relay and reads
/// Carpathian's models again. Without its keys, it turns itself off.
pub fn start(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    shared.background.clone().spawn(async move {
        let Ok(Some(row)) = shared.store.connect_row().await else {
            return;
        };
        let kept = blocking(&shared.connect.secrets, |keychain| keychain.get(KEYS)).await;
        let keys = kept.ok().flatten().and_then(|secret| Keys::from_secret(&secret).ok());
        let Some(keys) = keys else {
            tracing::warn!(
                "Remote connect's keys are gone from the keychain, so it was turned off"
            );
            let _ = turn_off(&shared, false).await;
            return;
        };
        lock(&shared.connect.live).keys = Some(Arc::new(keys));
        relay::start(&shared);
        if row.models {
            models::refresh(&shared).await;
        }
    });
}

/// Fails with `CONNECT_OFF` while remote connect is off, and answers the app row otherwise.
///
/// # Errors
///
/// As described, and when the store can't be read.
pub(super) async fn on(shared: &Shared) -> Result<ConnectRow, RpcError> {
    shared.store.connect_row().await?.ok_or_else(|| {
        RpcError::new(ErrorCode::CONNECT_OFF, "Remote connect is off. Turn it on first.")
    })
}

/// Makes and keeps this computer's keys, registers it, and records the app.
async fn register(shared: &Shared) -> Result<(), RpcError> {
    let crypto = |error: super::ConnectError| internal(error.to_string());
    let keys = Keys::generate().map_err(crypto)?;
    let secret = keys.to_secret().map_err(crypto)?;
    let kept = blocking(&shared.connect.secrets, move |keychain| keychain.set(KEYS, &secret));
    kept.await.map_err(|error| internal(error.to_string()))?;
    let protocol = CURRENT.to_string();
    let app = NewApp {
        name: computer_name(),
        protocol: protocol.clone(),
        box_key: keys.box_key().map_err(crypto)?,
        sign_key: keys.sign_key(),
    };
    let carpathian = shared.connect.login.carpathian();
    let registered = shared.connect.authorized(|token| {
        let app = app.clone();
        async move { carpathian.register(&token, &app).await }
    });
    let Registered { app_id, organization } = registered.await.map_err(|error| failed(&error))?;
    let (organization_id, organization_name) = (organization.id, organization.name);
    let row = ConnectRow { app_id, organization_id, organization_name, protocol, models: false };
    shared.store.save_connect(row).await?;
    let mut live = lock(&shared.connect.live);
    live.keys = Some(Arc::new(keys));
    live.removed = false;
    Ok(())
}

/// Stops the relay connection and every remote call it started.
fn stop(shared: &Shared) {
    let mut live = lock(&shared.connect.live);
    if let Some(stop) = live.stop.take() {
        stop.cancel();
    }
    live.outbox = None;
    live.online = false;
}

/// Forgets everything remote connect kept here: the sign-in, the keys, the app and paired
/// list, and Carpathian's models when it added them. Each step is a best effort, logged when
/// it fails, so one refusal never leaves the rest behind.
async fn forget(shared: &Shared) {
    let connect = &shared.connect;
    if let Err(error) = connect.login.sign_out().await {
        tracing::warn!(%error, "Remote connect's sign-in couldn't be deleted");
    }
    if let Err(error) = blocking(&connect.secrets, |keychain| keychain.delete(KEYS)).await {
        tracing::warn!(%error, "Remote connect's keys couldn't be deleted");
    }
    if let Err(error) = models::drop_provider(shared).await {
        tracing::warn!(error = %error.message, "Carpathian's models couldn't be removed");
    }
    if let Err(error) = shared.store.clear_connect().await {
        tracing::warn!(%error, "Remote connect's paired list couldn't be deleted");
    }
    *lock(&connect.live) = Live::default();
}

/// The name Carpathian shows for this computer: its host name when the system says it.
fn computer_name() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.trim().is_empty()))
        .unwrap_or_else(|| format!("Synevyr on {}", std::env::consts::OS))
}
