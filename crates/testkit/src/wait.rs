//! A test's wait on a fake, which fails the test when what it waits for never comes, instead of
//! hanging it.

#[cfg(test)]
pub(crate) mod tests;

use std::time::Duration;

use tokio::sync::Notify;

/// How long a test waits on a fake: for a request the fake holds to arrive, or for a client to
/// hang up on one. Far longer than either takes on loopback, and far shorter than the daemon's
/// read timeouts, which would end a call nobody cancelled.
pub(crate) const WAIT_LIMIT: Duration = Duration::from_secs(10);

/// Waits until a fake sends `signal`.
///
/// # Panics
///
/// When `signal` doesn't come within [`WAIT_LIMIT`], saying `missing` and then `why`, so the
/// test fails instead of hanging.
pub(crate) async fn wait_for(signal: &Notify, missing: &str, why: &str) {
    let came = tokio::time::timeout(WAIT_LIMIT, signal.notified()).await;
    assert!(came.is_ok(), "{missing} within {WAIT_LIMIT:?}: {why}");
}
