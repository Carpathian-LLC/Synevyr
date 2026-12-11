//! This computer's side of pairing: it answers a browser's `pair_request` with a
//! commitment, reveals its nonce once the browser sends one, shows the code, and sends the
//! person's decision, signed. A browser is recorded as paired only after the person here
//! confirms the code.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Map, Value, json};
use synevyr_protocol::methods::{ConnectResult, PairDecideParams, PairingInfo};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio::time::Instant;

use super::keys::{self, is_public_key};
use super::pairing::{PairKeys, code, commit, decision};
use super::{ConnectError, switch};
use crate::context::{Shared, internal, lock};

/// How long a pairing waits for the person before it's dropped, as Carpathian ends it then.
pub(super) const PAIRING_LIFETIME: Duration = Duration::from_mins(5);
/// The most pairings waiting at once. Carpathian allows 5 requests an hour, so more is noise.
const MAX_PAIRINGS: usize = 5;
/// The name a browser gets when its request doesn't carry one.
const UNNAMED: &str = "Browser";
/// The longest browser name kept, in characters.
const MAX_NAME: usize = 64;
/// The size of each side's nonce, in bytes.
const NONCE_LEN: usize = 32;

/// A pairing waiting for the browser's nonce or the person's decision.
pub(super) struct Pairing {
    keys: PairKeys,
    peer: String,
    name: String,
    app_nonce: String,
    peer_nonce: Option<String>,
    started: Instant,
}

impl Pairing {
    /// The code both screens show, once the browser sent its nonce.
    fn code(&self) -> Option<String> {
        let peer_nonce = self.peer_nonce.as_deref()?;
        code(&self.keys, &self.app_nonce, peer_nonce).ok()
    }
}

/// The pairings still waiting, dropping those past [`PAIRING_LIFETIME`].
pub(super) fn listed(pairings: &mut HashMap<String, Pairing>) -> Vec<PairingInfo> {
    pairings.retain(|_, pairing| pairing.started.elapsed() < PAIRING_LIFETIME);
    let mut listed: Vec<PairingInfo> = pairings
        .iter()
        .map(|(id, pairing)| PairingInfo {
            pairing_id: id.clone(),
            name: pairing.name.clone(),
            code: pairing.code(),
        })
        .collect();
    listed.sort_by(|a, b| a.pairing_id.cmp(&b.pairing_id));
    listed
}

/// Answers a `pair_request` with a `pair_commit`.
///
/// # Errors
///
/// Fails when the frame isn't a pairing request with two public keys, when too many
/// pairings are waiting, or when the system's randomness fails.
pub(super) async fn request(
    shared: &Shared,
    frame: &Map<String, Value>,
) -> Result<(), ConnectError> {
    let (pairing_id, peer) = (text(frame, "pairing_id")?, text(frame, "from")?);
    let (peer_sign_key, peer_box_key) = (text(frame, "sign_key")?, text(frame, "box_key")?);
    if !is_public_key(&peer_sign_key) || !is_public_key(&peer_box_key) {
        return Err(ConnectError::Malformed("a pairing key isn't a public key".to_owned()));
    }
    let name = frame.get("name").and_then(Value::as_str).map_or(UNNAMED, str::trim);
    let name: String =
        if name.is_empty() { UNNAMED } else { name }.chars().take(MAX_NAME).collect();
    let (app_id, mine) = me(shared).await?;
    let keys = PairKeys {
        pairing_id: pairing_id.clone(),
        app_sign_key: mine.sign_key(),
        app_box_key: mine.box_key()?,
        peer_sign_key,
        peer_box_key,
    };
    let app_nonce = keys::random(NONCE_LEN)?;
    let commitment = commit(&keys, &app_nonce)?;
    {
        let mut live = lock(&shared.connect.live);
        listed(&mut live.pairings);
        if live.pairings.len() >= MAX_PAIRINGS && !live.pairings.contains_key(&pairing_id) {
            return Err(ConnectError::Malformed("too many pairings are waiting".to_owned()));
        }
        let pairing = Pairing {
            keys,
            peer: peer.clone(),
            name,
            app_nonce,
            peer_nonce: None,
            started: Instant::now(),
        };
        live.pairings.insert(pairing_id.clone(), pairing);
    }
    let sent = frame_to(&peer, &app_id, "pair_commit", &pairing_id, ("commit", &commitment));
    shared.connect.to_relay(sent);
    Ok(())
}

/// Takes the browser's `pair_nonce` and answers with `pair_reveal`, after which both screens
/// can show the code.
///
/// # Errors
///
/// Fails when the frame isn't a nonce for a pairing waiting on one from its sender.
pub(super) async fn nonce(shared: &Shared, frame: &Map<String, Value>) -> Result<(), ConnectError> {
    let (pairing_id, peer) = (text(frame, "pairing_id")?, text(frame, "from")?);
    let peer_nonce = text(frame, "nonce")?;
    if keys::decode(&peer_nonce)?.len() != NONCE_LEN {
        return Err(ConnectError::Malformed("the nonce isn't 32 bytes".to_owned()));
    }
    let (app_id, _) = me(shared).await?;
    let app_nonce = {
        let mut live = lock(&shared.connect.live);
        listed(&mut live.pairings);
        let waiting = live.pairings.get_mut(&pairing_id);
        let Some(pairing) = waiting.filter(|p| p.peer == peer && p.peer_nonce.is_none()) else {
            return Err(ConnectError::Malformed("no pairing waits on that nonce".to_owned()));
        };
        pairing.peer_nonce = Some(peer_nonce);
        pairing.app_nonce.clone()
    };
    let sent = frame_to(&peer, &app_id, "pair_reveal", &pairing_id, ("nonce", &app_nonce));
    shared.connect.to_relay(sent);
    Ok(())
}

/// Sends the person's decision on a pairing whose code they checked, and records the browser
/// as paired when they chose Pair.
///
/// # Errors
///
/// Fails with `CONNECT_OFF` while remote connect is off, `PAIRING_NOT_FOUND` when no
/// pairing with that id shows a code, and when the store refuses.
pub async fn decide(shared: &Shared, params: PairDecideParams) -> Result<ConnectResult, RpcError> {
    let row = switch::on(shared).await?;
    let mine = shared.connect.keys().ok_or_else(|| internal("Remote connect has no keys."))?;
    let pairing = {
        let mut live = lock(&shared.connect.live);
        listed(&mut live.pairings);
        let shown = live.pairings.get(&params.pairing_id).is_some_and(|p| p.peer_nonce.is_some());
        shown.then(|| live.pairings.remove(&params.pairing_id)).flatten()
    };
    let Some(pairing) = pairing else {
        let why = "No pairing with that id is waiting on you.";
        return Err(RpcError::new(ErrorCode::PAIRING_NOT_FOUND, why));
    };
    let (kind, word) =
        if params.accept { ("pair_accept", "accept") } else { ("pair_decline", "decline") };
    let signed = decision(&pairing.keys, word).map_err(|error| internal(error.to_string()))?;
    let sig = mine.sign(&signed);
    let sent = frame_to(&pairing.peer, &row.app_id, kind, &params.pairing_id, ("sig", &sig));
    shared.connect.to_relay(sent);
    if params.accept {
        let keys = pairing.keys;
        let (sign_key, box_key) = (keys.peer_sign_key, keys.peer_box_key);
        shared.store.add_peer(pairing.peer, pairing.name, sign_key, box_key).await?;
    }
    switch::status(shared).await
}

/// This computer's app id and keys, which pairing needs remote connect on for.
async fn me(shared: &Shared) -> Result<(String, std::sync::Arc<keys::Keys>), ConnectError> {
    let off = || ConnectError::Malformed("remote connect is off".to_owned());
    let row = shared.store.connect_row().await.ok().flatten().ok_or_else(off)?;
    Ok((row.app_id, shared.connect.keys().ok_or_else(off)?))
}

/// A pairing frame of `kind` from this computer to `peer`, carrying one more field.
fn frame_to(peer: &str, app_id: &str, kind: &str, pairing_id: &str, field: (&str, &str)) -> String {
    let mut frame = json!({ "type": kind, "pairing_id": pairing_id, "from": app_id, "to": peer });
    if let Some(members) = frame.as_object_mut() {
        members.insert(field.0.to_owned(), json!(field.1));
    }
    frame.to_string()
}

/// The string field `name` of `frame`.
fn text(frame: &Map<String, Value>, name: &str) -> Result<String, ConnectError> {
    let value = frame.get(name).and_then(Value::as_str).filter(|value| !value.is_empty());
    value.map(str::to_owned).ok_or_else(|| ConnectError::Malformed(format!("no {name}")))
}
