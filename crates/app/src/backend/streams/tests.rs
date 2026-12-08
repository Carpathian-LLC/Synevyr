use tokio::sync::oneshot::error::TryRecvError;

use super::{EARLY_STOPS, Streams};

#[test]
fn early_stop_pushed_out_by_newer_ones_leaves_its_request_running() {
    let mut streams = Streams::default();
    streams.stop("old");
    for newer in 0..EARLY_STOPS {
        streams.stop(&format!("r{newer}"));
    }
    let mut old = streams.listen("old");
    assert_eq!(old.try_recv(), Err(TryRecvError::Empty));
}

/// The window reuses a request id when it follows a run again, so a stop pressed twice must not
/// stop the next stream as well.
#[test]
fn early_stop_sent_twice_stops_only_the_first_stream_with_its_request() {
    let mut streams = Streams::default();
    streams.stop("w1");
    streams.stop("w1");
    let mut first = streams.listen("w1");
    let mut next = streams.listen("w1");
    assert_eq!(
        (first.try_recv(), next.try_recv()),
        (Err(TryRecvError::Closed), Err(TryRecvError::Empty))
    );
}
