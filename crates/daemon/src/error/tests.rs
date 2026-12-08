use std::io;

use rusqlite::ffi;
use synevyr_testkit::{FakeProvider, assert_says_what_to_do_next};

use super::{DaemonError, IoAction, http_cause};
use crate::state::StateError;

/// The home folder every case names.
const HOME: &str = "/home/synevyr";

/// What SQLite reports for `code`, as opening or migrating the store fails.
fn sqlite(code: i32) -> StateError {
    StateError::Sqlite(rusqlite::Error::SqliteFailure(ffi::Error::new(code), None))
}

/// What a folder the account can't touch reports.
fn denied() -> io::Error {
    io::Error::from(io::ErrorKind::PermissionDenied)
}

/// What a system out of file handles reports, as an accept fails at runtime.
fn too_many_open_files() -> io::Error {
    io::Error::other("Too many open files")
}

#[test]
fn io_reading_the_home_says_to_check_the_account_can_open_it() {
    let error = DaemonError::io(IoAction::Read, HOME)(denied());
    assert_says_what_to_do_next(
        &error,
        "Make sure your account can open it, then start Synevyr again",
    );
}

#[test]
fn io_creating_the_home_says_to_check_the_account_can_write_there() {
    let error = DaemonError::io(IoAction::Create, HOME)(denied());
    assert_says_what_to_do_next(
        &error,
        "Make sure your account can write there, then start Synevyr again",
    );
}

#[test]
fn io_removing_a_stale_socket_says_to_check_the_account_can_write_there() {
    let error = DaemonError::io(IoAction::RemoveStaleSocket, HOME)(denied());
    assert_says_what_to_do_next(
        &error,
        "Make sure your account can write there, then start Synevyr again",
    );
}

#[test]
fn io_restricting_the_home_says_to_check_the_account_owns_it() {
    let error = DaemonError::io(IoAction::Restrict, HOME)(denied());
    assert_says_what_to_do_next(&error, "Make sure your account owns it, then start Synevyr again");
}

#[test]
fn io_claiming_the_socket_says_to_start_synevyr_again() {
    let error = DaemonError::io(IoAction::Listen, HOME)(too_many_open_files());
    assert_says_what_to_do_next(
        &error,
        "Start Synevyr again, and if this keeps happening, restart your computer",
    );
}

/// The daemon logs this one and takes connections again by itself, so starting again is only
/// the step when the refusal keeps coming back.
#[test]
fn io_accepting_connections_says_what_to_do_only_if_it_keeps_happening() {
    let error = DaemonError::io(IoAction::Accept, HOME)(too_many_open_files());
    assert_says_what_to_do_next(
        &error,
        "If this keeps happening, quit Synevyr and start it again, and if that doesn't help, \
         restart your computer",
    );
}

/// What the HTTP client reports when it can't start. On Linux with no CA certificates the
/// cause is the system's empty root store, which this Mac can't produce, so a header the client
/// refuses stands in: the client hides either cause behind "builder error".
fn client_refused() -> DaemonError {
    DaemonError::Http(reqwest::Client::builder().user_agent("\n").build().unwrap_err())
}

#[test]
fn http_names_the_cause_the_client_hides_behind_builder_error() {
    let message = client_refused().to_string();
    assert!(message.contains("failed to parse header value"), "{message}");
    assert!(!message.contains("builder error"), "{message}");
}

#[test]
fn http_cause_of_a_client_that_wont_start_names_what_it_refused() {
    let error = reqwest::Client::builder().user_agent("\n").build().unwrap_err();

    let cause = http_cause(error);

    assert!(cause.contains("failed to parse header value"), "{cause}");
}

/// A closed port is refused on every OS, in the system's own words: "Connection refused" on
/// macOS and Linux, "actively refused it" on Windows. The address, and the token in it, stay
/// out.
#[tokio::test]
async fn http_cause_of_a_closed_port_names_the_refusal_without_the_address() {
    let url =
        format!("{}/models?key=secret-6a0f2e91", FakeProvider::closed_address().await.unwrap());
    let error = reqwest::Client::new().get(&url).send().await.unwrap_err();

    let cause = http_cause(error);

    assert!(cause.contains("refused"), "{cause}");
    for hidden in ["error sending request", "secret-6a0f2e91", "127.0.0.1"] {
        assert!(!cause.contains(hidden), "{cause}");
    }
}

#[test]
fn http_says_to_install_the_ca_certificates_then_start_again() {
    assert_says_what_to_do_next(
        &client_refused(),
        "Install your system's CA certificates, the ca-certificates package, through your \
         software manager, then start Synevyr again",
    );
}

#[test]
fn state_from_a_newer_synevyr_says_to_install_the_newest() {
    let error = DaemonError::from(StateError::TooNew { found: 9, known: 7 });
    assert!(error.to_string().contains("schema 9, this build knows 7"), "{error}");
    assert_says_what_to_do_next(&error, "Install the newest Synevyr, then start it");
}

#[test]
fn state_on_a_full_disk_says_to_free_up_space() {
    let error = DaemonError::from(sqlite(ffi::SQLITE_FULL));
    assert!(error.to_string().contains("database or disk is full"), "{error}");
    assert_says_what_to_do_next(&error, "Free up space on your disk, then start Synevyr again");
}

#[test]
fn state_failing_another_way_says_to_start_synevyr_again() {
    for error in [sqlite(ffi::SQLITE_IOERR), StateError::Worker("it stopped".to_owned())] {
        assert_says_what_to_do_next(
            &DaemonError::from(error),
            "Start Synevyr again, and if this keeps happening, restart your computer",
        );
    }
}
