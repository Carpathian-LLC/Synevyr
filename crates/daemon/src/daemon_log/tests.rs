use std::sync::Mutex;

use tracing::subscriber::with_default;

use super::capture::Capture;
use super::{DaemonLog, MAX_QUEUED, Writer, parts};

/// Each line of `text` without the time it starts with, after checking that time has the
/// shape RFC 3339 gives a time in UTC, such as `2026-12-08T09:14:03.12Z`.
fn bodies(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            let (time, body) = line.split_once(' ').unwrap();
            let shape: String =
                time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
            assert!(shape.starts_with("0000-00-00T00:00:00") && shape.ends_with('Z'), "{line}");
            body.to_owned()
        })
        .collect()
}

#[test]
fn daemon_log_warning_is_one_line_with_its_level_target_message_and_fields() {
    let capture = Capture::start().unwrap();
    tracing::warn!(integration = "github", attempt = 2, "couldn't close {}", "the server");
    let line = "WARN synevyr_daemon::daemon_log::tests: couldn't close the server \
                integration=github attempt=2";
    assert_eq!(bodies(&capture.text()), [line]);
}

#[test]
fn daemon_log_keeps_info_and_above_and_leaves_out_debug_and_trace() {
    let capture = Capture::start().unwrap();
    tracing::trace!("trace");
    tracing::debug!("debug");
    tracing::info!("info");
    tracing::error!("error");
    let levels: Vec<_> = bodies(&capture.text())
        .iter()
        .map(|body| body.split(' ').next().unwrap().to_owned())
        .collect();
    assert_eq!(levels, ["INFO", "ERROR"]);
}

#[test]
fn daemon_log_leaves_out_events_from_outside_synevyr() {
    let capture = Capture::start().unwrap();
    tracing::warn!(target: "hyper::proto::h1", "from a dependency");
    tracing::warn!("from Synevyr");
    let text = capture.text();
    assert!(!text.contains("from a dependency"), "{text}");
    assert_eq!(bodies(&text).len(), 1, "{text}");
}

#[test]
fn daemon_log_line_breaks_in_a_message_or_field_are_escaped_onto_one_line() {
    let capture = Capture::start().unwrap();
    tracing::warn!(stderr = "a\nb", "first\r\nsecond\u{2028}third\u{1b}");
    let line = "WARN synevyr_daemon::daemon_log::tests: first\\r\\nsecond\\u{2028}third\\u{1b} \
                stderr=a\\nb";
    assert_eq!(bodies(&capture.text()), [line]);
}

#[test]
fn daemon_log_characters_that_hide_or_reorder_text_in_a_field_are_escaped() {
    let capture = Capture::start().unwrap();
    tracing::warn!(tool = "gnp\u{202e}exe\u{e0041}", "left out a tool");
    let line = "WARN synevyr_daemon::daemon_log::tests: left out a tool \
                tool=gnp\\u{202e}exe\\u{e0041}";
    assert_eq!(bodies(&capture.text()), [line]);
}

/// Logs from a call site that only the test below reaches, so no other test decides what
/// tracing caches for it.
fn warn_from_a_call_site_of_its_own() {
    tracing::warn!("from a call site another thread reached first");
}

#[test]
fn capture_of_a_call_site_another_thread_reached_first_keeps_its_events() {
    let capture = Capture::start().unwrap();
    std::thread::spawn(warn_from_a_call_site_of_its_own).join().unwrap();
    warn_from_a_call_site_of_its_own();
    let line = "WARN synevyr_daemon::daemon_log::tests: from a call site another thread reached \
                first";
    assert_eq!(bodies(&capture.text()), [line]);
}

#[test]
fn daemon_log_falling_behind_drops_lines_past_the_queue_and_says_how_many() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("daemon.log");
    let (lines, sender, writer) = parts(path.clone());
    with_default(lines, || {
        for line in 0..MAX_QUEUED + 2 {
            tracing::warn!("line {line}");
        }
    });
    Writer::spawn(writer);
    DaemonLog { sender: Some(sender), waiting: Mutex::default() }.flush();
    let bodies = bodies(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(bodies.len(), MAX_QUEUED + 1);
    assert!(bodies.last().unwrap().ends_with(": left out 2 lines while the log fell behind"));
}

#[test]
fn daemon_log_keeps_lines_logged_before_it_starts_and_writes_them_once_it_does() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("daemon.log");
    let (lines, sender, writer) = parts(path.clone());
    let log = DaemonLog { sender: Some(sender), waiting: Mutex::new(Some(writer)) };
    with_default(lines, || tracing::warn!("before the start"));
    log.flush();
    assert!(!path.exists());
    log.start();
    log.flush();
    let line = "WARN synevyr_daemon::daemon_log::tests: before the start";
    assert_eq!(bodies(&std::fs::read_to_string(&path).unwrap()), [line]);
}

/// A host whose daemon fails to bind drops a log it never started, which must not wait
/// [`super::FLUSH_WAIT`] for a writer that isn't there.
#[test]
fn daemon_log_flush_before_it_starts_asks_nothing_of_the_writer() {
    let folder = tempfile::tempdir().unwrap();
    let (_lines, sender, writer) = parts(folder.path().join("daemon.log"));
    let log = DaemonLog { sender: Some(sender), waiting: Mutex::new(Some(writer)) };
    log.flush();
    assert!(log.waiting.lock().unwrap().as_ref().unwrap().receiver.try_recv().is_err());
}

#[test]
fn daemon_log_that_cannot_be_written_drops_lines_without_failing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("missing").join("daemon.log");
    let (lines, sender, writer) = parts(path.clone());
    Writer::spawn(writer);
    with_default(lines, || tracing::error!("lost"));
    DaemonLog { sender: Some(sender), waiting: Mutex::default() }.flush();
    assert!(!path.exists());
}
