use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use tokio::time::{Instant, sleep, sleep_until};

use super::{ACCEPT_RETRY, Accept, accept_until, replace_instance};
use crate::DaemonError;
use crate::daemon_log::capture::Capture;
use crate::error::IoAction;

/// Longer than every scripted step, so a test ends on its shutdown, never on a hang.
const LONG: Duration = Duration::from_secs(60);

/// A listener that plays back its script, then waits for ever, as a quiet socket does.
struct Scripted(VecDeque<Result<u8, DaemonError>>);

impl Accept for Scripted {
    type Stream = u8;

    async fn accept(&mut self) -> Result<u8, DaemonError> {
        match self.0.pop_front() {
            Some(next) => next,
            None => std::future::pending().await,
        }
    }
}

/// The refusal a system out of file handles gives, which passes once others close.
fn too_many_open_files() -> DaemonError {
    let error = io::Error::other("Too many open files");
    DaemonError::io(IoAction::Accept, "/home/synevyr/synevyr.sock")(error)
}

#[tokio::test(start_paused = true)]
async fn accept_until_a_refused_connection_serves_the_next_one_after_a_pause() {
    let start = Instant::now();
    let mut listener = Scripted(VecDeque::from([Err(too_many_open_files()), Ok(1)]));
    let mut served = Vec::new();
    accept_until(&mut listener, sleep(LONG), |stream| {
        served.push((stream, Instant::now()));
    })
    .await;
    assert_eq!(served, [(1, start + ACCEPT_RETRY)]);
}

#[tokio::test(start_paused = true)]
async fn accept_until_a_refused_connection_writes_why_to_the_daemon_log() {
    let log = Capture::start().unwrap();
    let mut listener = Scripted(VecDeque::from([Err(too_many_open_files())]));
    accept_until(&mut listener, sleep(ACCEPT_RETRY / 2), |_| {}).await;
    let warning = format!(
        "WARN synevyr_daemon::listener: the daemon will take connections again shortly error={}",
        too_many_open_files()
    );
    let text = log.text();
    assert!(text.lines().any(|line| line.ends_with(&warning)), "{text}");
}

#[tokio::test(start_paused = true)]
async fn accept_until_stopped_while_waiting_to_try_again_stops_at_once() {
    let stop = Instant::now() + ACCEPT_RETRY / 2;
    let mut listener = Scripted(VecDeque::from([Err(too_many_open_files())]));
    accept_until(&mut listener, sleep_until(stop), |_| {}).await;
    assert_eq!(Instant::now(), stop);
}

#[test]
fn replace_instance_after_a_failed_connection_puts_a_fresh_one_in_its_place() {
    let mut next = "failed";
    let refused = io::Error::other("the pipe refused the connection");

    let taken = replace_instance(&mut next, Err(refused), || Ok("fresh"));

    assert_eq!(taken.unwrap_err().to_string(), "the pipe refused the connection");
    assert_eq!(next, "fresh");
}

#[test]
fn replace_instance_after_a_connection_hands_it_over_and_keeps_a_fresh_one() {
    let mut next = "reached";

    let taken = replace_instance(&mut next, Ok(()), || Ok("fresh"));

    assert_eq!(taken.unwrap(), "reached");
    assert_eq!(next, "fresh");
}

#[test]
fn replace_instance_when_no_fresh_one_opens_keeps_the_one_it_has() {
    let mut next = "reached";
    let out_of_handles = || Err(io::Error::other("Too many open files"));

    let taken = replace_instance(&mut next, Ok(()), out_of_handles);

    assert_eq!(taken.unwrap_err().to_string(), "Too many open files");
    assert_eq!(next, "reached");
}
