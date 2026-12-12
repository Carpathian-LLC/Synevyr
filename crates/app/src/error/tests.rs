use std::io;

use synevyr_client::ClientError;
use synevyr_testkit::assert_names_no_command;

use super::{
    AppError, BrowserError, CommandError, NOT_FROM_THE_DAEMON, PickerError, WEBVIEW2_STEP,
};

/// The start box has no terminal next to it, so its text names no flag or command.
fn says_what_to_do_next(error: &AppError, next: &str) {
    let message = error.to_string();
    assert!(message.ends_with(next), "{message}");
    assert_names_no_command(&message);
}

#[test]
fn no_window_says_to_install_synevyr_again() {
    says_what_to_do_next(&AppError::NoWindow("main"), "Install Synevyr again, then open it.");
}

#[test]
fn no_tray_icon_says_to_install_synevyr_again() {
    says_what_to_do_next(&AppError::NoTrayIcon("synevyr"), "Install Synevyr again, then open it.");
}

#[test]
fn bug_at_start_says_to_open_synevyr_again_and_send_the_message() {
    let error = AppError::Bug("the store broke".to_owned());
    says_what_to_do_next(&error, "If it stops again, send this message to Carpathian.");
}

#[cfg(not(windows))]
#[test]
fn window_error_says_to_restart_then_open_synevyr_again() {
    let error = AppError::Window(tauri::Error::WindowNotFound);
    says_what_to_do_next(&error, "Restart your computer, then open Synevyr again.");
}

#[cfg(windows)]
#[test]
fn window_error_on_windows_gives_the_webview2_step() {
    let error = AppError::Window(tauri::Error::WindowNotFound);
    says_what_to_do_next(&error, WEBVIEW2_STEP);
}

/// `WebView2` draws the window on Windows. Synevyr's installer installs it only when it's
/// missing and leaves a damaged copy as it is, so the step is Microsoft's own download.
#[test]
fn webview2_step_sends_people_to_microsofts_download_page() {
    let next = "Download it from https://developer.microsoft.com/microsoft-edge/webview2/consumer, \
                install it, then open Synevyr again.";
    assert!(WEBVIEW2_STEP.starts_with("Restart your computer"), "{WEBVIEW2_STEP}");
    assert!(WEBVIEW2_STEP.ends_with(next), "{WEBVIEW2_STEP}");
}

#[test]
fn browser_error_names_the_address_and_what_to_do_next() {
    let source = tauri_plugin_opener::Error::Io(io::Error::other("no browser is set"));
    let error =
        CommandError::from(BrowserError { address: "https://carpathian.ai/synevyr", source });
    let message = "Synevyr couldn't open https://carpathian.ai/synevyr in your browser (no browser \
                   is set). Set a default browser in your system settings, or open the address \
                   yourself.";
    assert_eq!(
        error,
        CommandError { code: NOT_FROM_THE_DAEMON, message: message.to_owned(), field: None }
    );
}

#[test]
fn picker_error_says_the_picker_could_not_open_and_to_type_the_path_instead() {
    let error = CommandError::from(PickerError("the window has closed".to_owned()));
    let message = "Synevyr couldn't open the file picker (the window has closed). Type the \
                   program's full path instead.";
    let field = Some("/server/command".to_owned());
    assert_eq!(
        error,
        CommandError { code: NOT_FROM_THE_DAEMON, message: message.to_owned(), field }
    );
}

#[test]
fn command_error_of_a_program_the_app_could_not_find_points_at_the_command() {
    let error = CommandError::from(ClientError::ProgramNotFound { program: "npx".to_owned() });
    let message = "No program called npx is on your PATH. Give its full path.";
    let field = Some("/server/command".to_owned());
    assert_eq!(
        error,
        CommandError { code: NOT_FROM_THE_DAEMON, message: message.to_owned(), field }
    );
}
