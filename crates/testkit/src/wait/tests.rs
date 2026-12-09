use tokio::sync::Notify;

use super::{WAIT_LIMIT, wait_for};

/// Runs `wait` on the test's paused clock for twice [`WAIT_LIMIT`]. A wait that fails at its
/// limit panics first; one with no limit ends here without the panic its test expects, so that
/// test fails instead of hanging.
pub(crate) async fn run_past_the_limit(wait: impl Future<Output = ()>) {
    // Running out is the failure this reports, through the panic that never came.
    let _ = tokio::time::timeout(WAIT_LIMIT.saturating_mul(2), wait).await;
}

#[tokio::test(start_paused = true)]
async fn wait_for_a_signal_sent_before_the_limit_returns() {
    let signal = Notify::new();
    signal.notify_one();
    wait_for(&signal, "no signal", "it was sent").await;
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "no signal within 10s: none was sent")]
async fn wait_for_a_signal_never_sent_fails_naming_what_is_missing_and_why() {
    run_past_the_limit(wait_for(&Notify::new(), "no signal", "none was sent")).await;
}
