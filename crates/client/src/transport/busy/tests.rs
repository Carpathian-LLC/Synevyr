use std::cell::Cell;
use std::io;

use synevyr_protocol::home::ACCEPT_RETRY;
use tokio::time::Instant;

use super::{BUSY_WAIT, wait_out};

/// What a pipe with every instance taken reports, in a form every OS can build.
fn busy() -> io::Error {
    io::Error::from(io::ErrorKind::ResourceBusy)
}

fn is_busy(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::ResourceBusy
}

/// The worst case: the client's first try lands as the daemon starts its pause after a refused
/// connection, so every instance stays taken for the whole pause.
#[tokio::test(start_paused = true)]
async fn wait_out_busy_for_the_daemons_whole_pause_opens_once_it_ends() {
    let start = Instant::now();
    let open = || if start.elapsed() < ACCEPT_RETRY { Err(busy()) } else { Ok("opened") };

    let opened = wait_out(open, is_busy).await;

    assert_eq!(opened.unwrap(), "opened");
    assert!(start.elapsed() >= ACCEPT_RETRY, "{:?}", start.elapsed());
}

#[tokio::test(start_paused = true)]
async fn wait_out_busy_past_the_wait_gives_up_with_the_busy_error() {
    let start = Instant::now();

    let opened: io::Result<()> = wait_out(|| Err(busy()), is_busy).await;

    assert!(opened.is_err_and(|error| is_busy(&error)));
    assert!(start.elapsed() <= BUSY_WAIT, "{:?}", start.elapsed());
    assert!(start.elapsed() > ACCEPT_RETRY, "{:?}", start.elapsed());
}

/// Nothing listening isn't a busy pipe, so the client reports it at once.
#[tokio::test(start_paused = true)]
async fn wait_out_another_error_returns_it_after_one_try() {
    let start = Instant::now();
    let tries = Cell::new(0);
    let open = || {
        tries.set(tries.get() + 1);
        Err::<(), _>(io::Error::from(io::ErrorKind::NotFound))
    };

    let opened = wait_out(open, is_busy).await;

    assert!(opened.is_err_and(|error| error.kind() == io::ErrorKind::NotFound));
    assert_eq!(tries.get(), 1);
    assert_eq!(start.elapsed(), std::time::Duration::ZERO);
}

/// The client's wait and the daemon's pause are tied, so a change to either keeps the client
/// waiting longer than the daemon pauses.
#[test]
fn busy_wait_is_longer_than_the_daemons_accept_retry() {
    assert!(BUSY_WAIT > ACCEPT_RETRY, "{BUSY_WAIT:?} against {ACCEPT_RETRY:?}");
}
