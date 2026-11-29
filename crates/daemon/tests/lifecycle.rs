//! The daemon's life: one per home, a private socket, clean recovery from a crash.

use std::sync::Arc;

use synevyr_daemon::{Daemon, DaemonError, MemoryStore};
use synevyr_protocol::Home;
use synevyr_testkit::TestDaemon;

#[tokio::test]
async fn bind_second_daemon_on_a_served_home_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let second = Daemon::bind(daemon.home(), Arc::new(MemoryStore::default())).await;
    assert!(matches!(second, Err(DaemonError::AlreadyRunning(_))));
    daemon.client().await.unwrap().status().await.unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn bind_leaves_the_home_and_socket_readable_only_by_their_owner() {
    use std::os::unix::fs::PermissionsExt;
    let daemon = TestDaemon::start().await.unwrap();
    let mode =
        |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(daemon.home().root()), 0o700);
    assert_eq!(mode(&daemon.home().endpoint().unwrap()), 0o600);
}

#[cfg(unix)]
#[tokio::test]
async fn bind_over_a_socket_left_by_a_crash_takes_it_over() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    std::fs::create_dir_all(home.root()).unwrap();
    set_mode(home.root(), 0o700);
    let socket = home.endpoint().unwrap();
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());
    assert!(socket.exists(), "the stale socket file is in place");
    let daemon = Daemon::bind(&home, Arc::new(MemoryStore::default())).await.unwrap();
    assert_eq!(daemon.endpoint(), socket);
}

#[cfg(unix)]
#[expect(clippy::unwrap_used, reason = "test code may panic, because a panic is how a test fails")]
fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[expect(clippy::unwrap_used, reason = "test code may panic, because a panic is how a test fails")]
fn mode_of(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
#[tokio::test]
async fn bind_existing_shared_folder_with_files_is_refused_and_left_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("notes.txt"), "mine").unwrap();
    set_mode(folder.path(), 0o755);
    let home = Home::at(folder.path());
    let error = Daemon::bind(&home, Arc::new(MemoryStore::default())).await.err().unwrap();
    assert!(matches!(error, DaemonError::HomeNotPrivate(_)), "{error}");
    assert!(error.to_string().contains("--home"), "{error}");
    assert_eq!(mode_of(folder.path()), 0o755);
    assert!(!home.state_file().exists());
}

#[cfg(unix)]
#[tokio::test]
async fn bind_existing_empty_folder_is_made_private() {
    let folder = tempfile::tempdir().unwrap();
    set_mode(folder.path(), 0o755);
    let daemon = Daemon::bind(&Home::at(folder.path()), Arc::new(MemoryStore::default())).await;
    assert!(daemon.is_ok(), "{:?}", daemon.err());
    assert_eq!(mode_of(folder.path()), 0o700);
}

#[cfg(unix)]
#[tokio::test]
async fn bind_home_too_long_for_a_socket_fails_before_touching_anything() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("x".repeat(120)));
    let error = Daemon::bind(&home, Arc::new(MemoryStore::default())).await.err().unwrap();
    assert!(matches!(error, DaemonError::Endpoint(_)), "{error}");
    assert!(error.to_string().contains("--home"), "{error}");
    assert!(!home.root().exists());
}

#[tokio::test]
async fn run_stops_on_shutdown_and_removes_the_socket() {
    let daemon = TestDaemon::start().await.unwrap();
    let endpoint = daemon.home().endpoint().unwrap();
    daemon.stop().await.unwrap();
    if cfg!(unix) {
        assert!(!endpoint.exists());
    }
}
