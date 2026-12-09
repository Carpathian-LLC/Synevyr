#[cfg(unix)]
use std::path::Path;

use super::Home;
#[cfg(unix)]
use super::MAX_SOCKET_PATH;
use crate::ProtocolError;

#[test]
fn home_files_live_under_its_root() {
    let home = Home::at("/tmp/synevyr-a");
    assert_eq!(home.state_file(), std::path::Path::new("/tmp/synevyr-a/state.sqlite3"));
    assert_eq!(home.model_log(), std::path::Path::new("/tmp/synevyr-a/model-calls.jsonl"));
    assert_eq!(home.daemon_log(), std::path::Path::new("/tmp/synevyr-a/daemon.log"));
    assert_eq!(home.workspaces(), std::path::Path::new("/tmp/synevyr-a/workspaces"));
    assert_eq!(home.runtimes(), std::path::Path::new("/tmp/synevyr-a/runtimes"));
    if cfg!(unix) {
        assert_eq!(home.endpoint().unwrap(), std::path::Path::new("/tmp/synevyr-a/synevyr.sock"));
    }
}

/// The home inside `dir` whose socket path is `len` bytes long.
#[cfg(unix)]
fn home_with_socket_of(dir: &Path, len: usize) -> Home {
    let used = dir.join("").as_os_str().len() + "/synevyr.sock".len();
    Home::at(dir.join("a".repeat(len - used)))
}

#[cfg(unix)]
#[test]
fn endpoint_longer_than_a_unix_socket_allows_is_an_error_naming_the_limit() {
    let root = Path::new("/");
    let fits = home_with_socket_of(root, MAX_SOCKET_PATH).endpoint().unwrap();
    assert_eq!(fits.as_os_str().len(), MAX_SOCKET_PATH);
    let error = home_with_socket_of(root, MAX_SOCKET_PATH + 1).endpoint().unwrap_err();
    assert!(error.to_string().contains(&MAX_SOCKET_PATH.to_string()), "{error}");
}

/// The system takes a socket at the longest path the endpoint allows.
#[cfg(unix)]
#[test]
fn endpoint_at_the_limit_is_a_path_this_system_binds() {
    let dir = tempfile::tempdir().unwrap();
    let home = home_with_socket_of(dir.path(), MAX_SOCKET_PATH);
    std::fs::create_dir(home.root()).unwrap();

    let bound = std::os::unix::net::UnixListener::bind(home.endpoint().unwrap());

    assert!(bound.is_ok(), "{bound:?}");
}

/// The system refuses a socket one byte longer than the endpoint allows, so the limit is no
/// lower than it has to be.
#[cfg(unix)]
#[test]
fn socket_one_byte_past_the_limit_is_a_path_this_system_refuses() {
    let dir = tempfile::tempdir().unwrap();
    let home = home_with_socket_of(dir.path(), MAX_SOCKET_PATH + 1);
    std::fs::create_dir(home.root()).unwrap();

    let bound = std::os::unix::net::UnixListener::bind(home.root().join("synevyr.sock"));

    assert!(bound.is_err_and(|error| error.kind() == std::io::ErrorKind::InvalidInput));
}

/// A home whose socket path is 14 bytes past the limit.
#[cfg(unix)]
fn too_long() -> String {
    home_with_socket_of(Path::new("/"), MAX_SOCKET_PATH + 14).endpoint().unwrap_err().to_string()
}

#[cfg(unix)]
#[test]
fn endpoint_too_long_says_how_long_the_socket_path_is() {
    let error = too_long();
    let says = format!("is {} bytes long, more than the {MAX_SOCKET_PATH}", MAX_SOCKET_PATH + 14);
    assert!(error.contains(&says), "{error}");
}

#[cfg(unix)]
#[test]
fn endpoint_too_long_says_to_choose_a_home_with_a_shorter_path() {
    let error = too_long();
    let next = "The socket sits in Synevyr's home folder, so choose a home folder with a shorter \
                path, then try again";
    assert!(error.ends_with(next), "{error}");
}

#[cfg(unix)]
#[test]
fn home_errors_say_what_is_wrong_without_a_command_line_flag() {
    let too_long = home_with_socket_of(Path::new("/"), MAX_SOCKET_PATH + 1).endpoint().unwrap_err();
    for error in [ProtocolError::NoHome, too_long] {
        synevyr_testkit::assert_names_no_command(&error.to_string());
    }
}

#[test]
fn no_home_says_to_sign_in_again_then_ask_for_a_home_folder() {
    let message = ProtocolError::NoHome.to_string();
    let next = "Sign out and back in, then try again. If it happens again, ask whoever manages \
                this computer to give your account a home folder";
    assert!(message.ends_with(next), "{message}");
}

#[test]
fn fingerprint_is_the_published_fnv1a_hash() {
    assert_eq!(Home::at("").fingerprint(), 0xcbf2_9ce4_8422_2325);
    assert_eq!(Home::at("a").fingerprint(), 0xaf63_dc4c_8601_ec8c);
}

#[test]
fn fingerprint_differs_between_homes() {
    assert_ne!(Home::at("/tmp/a").fingerprint(), Home::at("/tmp/b").fingerprint());
}

#[test]
fn discover_finds_a_home_for_this_user() {
    assert!(Home::discover().unwrap().root().is_absolute());
}
