use std::time::{Duration, Instant};

use super::Stop;

/// A deadline far past the end of any test.
const LATER: Duration = Duration::from_secs(3_600);

#[test]
fn is_due_without_a_deadline_is_never_due() {
    assert!(!Stop::at(None).is_due());
}

#[test]
fn is_due_at_a_deadline_that_has_passed_is_due() {
    assert!(Stop::at(Some(Instant::now())).is_due());
    assert!(!Stop::at(Instant::now().checked_add(LATER)).is_due());
}

#[test]
fn is_due_once_its_guard_drops_is_due_for_every_clone() {
    let stop = Stop::at(Instant::now().checked_add(LATER));
    let reading = stop.clone();
    let guard = stop.cancel_on_drop();
    assert!(!reading.is_due());
    drop(guard);
    assert!(reading.is_due());
    assert!(stop.is_due());
}
