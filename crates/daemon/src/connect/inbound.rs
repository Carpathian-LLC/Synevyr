//! What arrives from the relay: pairing frames, acks and envelopes. Each envelope is checked
//! before anything in it runs, and one that fails a check is dropped with the reason logged
//! and its contents left out.

use std::sync::Arc;

use jiff::Timestamp;
use serde_json::Value;

use super::envelope::{Kind, MAX_ENVELOPE, open_envelope, signed_by};
use super::{ConnectError, pair, remote};
use crate::context::{Shared, lock};

/// Handles one frame from the relay, logging why when it's dropped.
pub(super) async fn frame(shared: &Arc<Shared>, text: &str) {
    if text.len() > MAX_ENVELOPE {
        tracing::info!("A relay frame was dropped: it's larger than the relay carries");
        return;
    }
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        tracing::info!("A relay frame was dropped: it isn't JSON");
        return;
    };
    let Some(fields) = frame.as_object() else {
        tracing::info!("A relay frame was dropped: it isn't an object");
        return;
    };
    let (kind, handled) = match fields.get("type").and_then(Value::as_str) {
        Some("envelope") => ("envelope", envelope(shared, &frame).await),
        Some("pair_request") => ("pair_request", pair::request(shared, fields).await),
        Some("pair_nonce") => ("pair_nonce", pair::nonce(shared, fields).await),
        Some("ack") => ("ack", Ok(())),
        _ => ("unknown", Err(ConnectError::Malformed("its type isn't one Synevyr takes".into()))),
    };
    if let Err(error) = handled {
        tracing::info!(%error, kind, "A relay frame was dropped");
    }
}

/// Opens and checks an envelope, then runs the call in it.
///
/// # Errors
///
/// Fails, and nothing runs, when remote connect is off, the seal doesn't open, the outer
/// fields and the sealed copy differ, `to` isn't this computer, it expired or sits too far
/// ahead, the sender isn't paired or its signature fails, the id was seen before, or it
/// isn't a call.
async fn envelope(shared: &Arc<Shared>, frame: &Value) -> Result<(), ConnectError> {
    let off = || ConnectError::Malformed("remote connect is off".to_owned());
    let me = shared.store.connect_row().await.ok().flatten().ok_or_else(off)?;
    let keys = shared.connect.keys().ok_or_else(off)?;
    let opened = open_envelope(&keys, frame)?;
    let outer = &opened.outer;
    let dropped = |why: &str| Err(ConnectError::Malformed(why.to_owned()));
    if outer.to != me.app_id {
        return dropped("it's addressed to another computer");
    }
    let now = Timestamp::now();
    let Some(expires) = outer.timely(now) else {
        return dropped("it expired, or expires further ahead than its kind lives");
    };
    let peers =
        shared.store.peers().await.map_err(|error| ConnectError::Malformed(error.to_string()))?;
    let Some(peer) = peers.into_iter().find(|peer| peer.peer_id == outer.from) else {
        return dropped("its sender isn't paired");
    };
    if !signed_by(&peer.sign_key, &opened.body) {
        return dropped("its signature doesn't check out");
    }
    {
        let mut live = lock(&shared.connect.live);
        live.seen.retain(|_, until| *until > now);
        if live.seen.contains_key(&outer.id) {
            return dropped("it was seen before");
        }
        live.seen.insert(outer.id.clone(), expires);
    }
    match Kind::parse(&outer.kind) {
        Some(Kind::Call) => {
            remote::call(shared, peer, opened);
            Ok(())
        }
        Some(Kind::Message) => dropped("messages between computers aren't handled yet"),
        _ => dropped("a browser doesn't send that kind"),
    }
}
