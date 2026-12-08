use std::error::Error;
use std::io;
use std::path::PathBuf;

use synevyr_testkit::assert_says_what_to_do_next;

use super::ClientError;

#[test]
fn impostor_says_to_restart_then_tell_whoever_manages_the_computer() {
    let error = ClientError::Impostor { endpoint: PathBuf::from(r"\\.\pipe\synevyr-0") };
    assert_says_what_to_do_next(
        &error,
        "Nothing was sent to it. Restart your computer, then try again. If it happens again, \
         tell whoever manages this computer",
    );
}

#[test]
fn not_running_holds_the_systems_reason_then_says_to_open_the_app() {
    let reason = io::Error::from(io::ErrorKind::NotFound);
    let said = reason.to_string();
    let error = ClientError::NotRunning { endpoint: PathBuf::from("/home/synevyr.sock"), reason };
    assert!(error.to_string().contains(&said), "{error}");
    assert_says_what_to_do_next(&error, "Open the Synevyr app, which starts one, then try again");
}

#[test]
fn io_says_to_try_again_then_restart() {
    let error = ClientError::Io(io::Error::from(io::ErrorKind::ConnectionReset));
    assert_says_what_to_do_next(
        &error,
        "Try again, and if this keeps happening, restart your computer",
    );
}

#[test]
fn closed_says_to_try_again() {
    assert_says_what_to_do_next(&ClientError::Closed, "before answering. Try again");
}

#[test]
fn no_current_folder_holds_the_systems_reason_once() {
    let error = ClientError::NoCurrentFolder(io::Error::from(io::ErrorKind::NotFound));
    let message = error.to_string();
    assert!(message.starts_with("Synevyr couldn't read the current folder: "), "{message}");
    assert!(error.source().is_none(), "{message}: {:?}", error.source());
}
