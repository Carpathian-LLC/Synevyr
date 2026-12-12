//! The levels Carpathian last confirmed, kept in the store so they outlast a restart. The
//! daemon takes them back when it starts and asks Carpathian again every
//! [`ENTITLEMENT_MAX_AGE`] in the background, so a person offline keeps what they hold until
//! [`OFFLINE_GRACE`](crate::access::OFFLINE_GRACE) runs out.

use std::sync::Arc;

use jiff::Timestamp;
use tokio::time::MissedTickBehavior;

use crate::access::ENTITLEMENT_MAX_AGE;
use crate::account::Confirmed;
use crate::context::Shared;

/// Takes back the levels kept in the store, if any.
pub async fn restore(shared: &Shared) {
    let kept = match shared.store.kept_access().await {
        Ok(kept) => kept,
        Err(error) => {
            tracing::warn!(%error, "Synevyr couldn't read the access levels it kept");
            return;
        }
    };
    let Some((json, confirmed_at)) = kept else { return };
    let kept = serde_json::from_str::<Confirmed>(&json).ok();
    let confirmed = Timestamp::from_second(confirmed_at).ok();
    if let Some((kept, confirmed)) = kept.zip(confirmed) {
        shared.account.restore(kept, confirmed);
    }
}

/// Keeps the levels held in the store, or deletes the kept copy when none are held.
pub async fn save(shared: &Shared) {
    let saved = match shared.account.confirmed() {
        Some((held, confirmed)) => match serde_json::to_string(&held) {
            Ok(json) => shared.store.keep_access(json, confirmed.as_second()).await,
            Err(_) => return,
        },
        None => shared.store.forget_access().await,
    };
    if let Err(error) = saved {
        tracing::warn!(%error, "Synevyr couldn't keep the access levels");
    }
}

/// Asks Carpathian for the levels now and every [`ENTITLEMENT_MAX_AGE`] after, keeping each
/// answer, until the daemon stops.
pub fn keep_confirmed(shared: &Arc<Shared>) {
    let held = Arc::clone(shared);
    shared.background.spawn(async move {
        let stopping = held.stopping.clone();
        tokio::select! {
            () = stopping.cancelled() => {}
            () = every_check(&held) => {}
        }
    });
}

/// Refreshes and keeps the levels every [`ENTITLEMENT_MAX_AGE`], starting now.
async fn every_check(shared: &Shared) {
    let mut every = tokio::time::interval(ENTITLEMENT_MAX_AGE);
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        every.tick().await;
        shared.account.refresh().await;
        save(shared).await;
    }
}
