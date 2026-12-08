//! The daemon log installs once per process. This file holds one test, since installing sets
//! the subscriber for the whole test binary.

use synevyr_daemon::DaemonLog;
use synevyr_protocol::Home;

#[test]
fn install_twice_installs_the_first_home_s_log_once_and_both_handles_reach_it() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (first, second) = (Home::at(first.path()), Home::at(second.path()));

    let installed = DaemonLog::install(&first);
    let again = DaemonLog::install(&second);
    tracing::warn!(target: "synevyr_daemon::tests", "logged after both installs");
    again.start();
    installed.start();
    again.flush();

    let text = std::fs::read_to_string(first.daemon_log()).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].ends_with(&format!(": Synevyr {} started", synevyr_daemon::VERSION)));
    assert!(lines[1].ends_with(": logged after both installs"));
    assert!(!second.daemon_log().exists());
    drop(installed);
}
