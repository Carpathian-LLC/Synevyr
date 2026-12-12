//! Why the app could not start, and how a failed command reaches the window.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::path::PathBuf;

use serde::Serialize;
use synevyr_client::ClientError;
use synevyr_daemon::DaemonError;
use synevyr_protocol::ProtocolError;

/// The app could not start.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The user's home folder could not be found.
    #[error(transparent)]
    Home(#[from] ProtocolError),
    /// A daemon is there but answered wrongly.
    #[error(transparent)]
    Client(#[from] ClientError),
    /// No daemon was running and this app could not start one.
    #[error(transparent)]
    Daemon(#[from] DaemonError),
    /// The window or the menu bar icon could not open.
    #[error("Synevyr couldn't open its window or its icon ({}). {}", .0, WINDOW_NEXT_STEP)]
    Window(#[from] tauri::Error),
    /// `tauri.conf.json` declares no window with the label the app looks for. Only a broken
    /// build does that, so the fix is a fresh copy.
    #[error(
        "This copy of Synevyr is incomplete: its tauri.conf.json declares no window with the \
         label `{0}`. Install Synevyr again, then open it."
    )]
    NoWindow(&'static str),
    /// `tauri.conf.json` declares no menu bar icon with the id the app looks for. Only a broken
    /// build does that, so the fix is a fresh copy.
    #[error(
        "This copy of Synevyr is incomplete: its tauri.conf.json declares no tray icon with the \
         id `{0}`. Install Synevyr again, then open it."
    )]
    NoTrayIcon(&'static str),
    /// A startup step hit a bug and stopped, with what it said. Without this a launch from the
    /// Dock, the Start menu or a desktop launcher would close without a word.
    #[error(
        "Synevyr hit a bug while it was starting ({0}). Open it again. If it stops again, send \
         this message to Carpathian."
    )]
    Bug(String),
}

/// What to do when the window or the icon couldn't open: the Windows step on Windows, the
/// restart everywhere else. Both compile on every system, so each one's text is tested on all.
const WINDOW_NEXT_STEP: &str = if cfg!(windows) { WEBVIEW2_STEP } else { RESTART_STEP };

/// A restart clears a system that ran out of windows or handles.
const RESTART_STEP: &str = "Restart your computer, then open Synevyr again.";

/// On Windows, Microsoft Edge `WebView2` Runtime draws the window. Synevyr's installer installs
/// it only when it's missing and leaves a damaged copy as it is, so the step after a restart is
/// the page Microsoft sends people to for the Evergreen runtime.
const WEBVIEW2_STEP: &str = "Restart your computer, then open Synevyr again. If it still won't \
                             open, Microsoft Edge WebView2 Runtime, which draws Synevyr's \
                             window, may be damaged. Download it from \
                             https://developer.microsoft.com/microsoft-edge/webview2/consumer, \
                             install it, then open Synevyr again.";

/// Open at login couldn't be checked or changed.
#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    /// This copy runs from a place macOS removes, so an item pointed at it would start nothing.
    #[error(
        "Open at login can't start this copy of Synevyr: it runs from its disk image or from a \
         temporary folder, and both are gone by the next sign-in. Drag Synevyr into \
         Applications, open it from there, then turn on Open at login."
    )]
    TemporaryCopy,
    /// The system's login items couldn't be read or changed.
    #[error(
        "Synevyr couldn't check or change Open at login ({0}). You can add Synevyr to the login \
         items in your system settings instead."
    )]
    System(#[from] auto_launch::Error),
}

/// The code a failed command carries when the failure wasn't the daemon's answer. Neither
/// JSON-RPC's own codes nor Synevyr's use 0, so the window can't mistake it for one.
pub(crate) const NOT_FROM_THE_DAEMON: i32 = 0;

/// A failed command as the window receives it: the protocol's error code, or
/// [`NOT_FROM_THE_DAEMON`], and what to tell the user.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CommandError {
    /// The JSON-RPC error code, so the window can tell a cancellation from a failure.
    pub code: i32,
    /// What failed and what to do next.
    pub message: String,
    /// The JSON Pointer to the param to fix, such as `/name`, so the window can show the message
    /// on that field: the one the daemon refused, or one the app couldn't prepare, such as
    /// `/server/command` for a program it couldn't find. Sent only when there's one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

impl From<ClientError> for CommandError {
    fn from(error: ClientError) -> Self {
        let code = error.rpc().map_or(NOT_FROM_THE_DAEMON, |rpc| rpc.code.0);
        let field = error.field().map(Cow::into_owned);
        Self { code, message: error.to_string(), field }
    }
}

impl From<LoginError> for CommandError {
    fn from(error: LoginError) -> Self {
        Self::from(&error)
    }
}

/// The reason Open at login is unavailable, which the app keeps for every call that asks.
impl From<&LoginError> for CommandError {
    fn from(error: &LoginError) -> Self {
        Self { code: NOT_FROM_THE_DAEMON, message: error.to_string(), field: None }
    }
}

impl From<auto_launch::Error> for CommandError {
    fn from(error: auto_launch::Error) -> Self {
        LoginError::from(error).into()
    }
}

/// The user's browser couldn't open a page.
#[derive(Debug, thiserror::Error)]
#[error(
    "Synevyr couldn't open {address} in your browser ({source}). Set a default browser in your \
     system settings, or open the address yourself."
)]
pub struct BrowserError {
    /// The page's address, so the user can open it by hand.
    pub address: &'static str,
    /// Why the system couldn't open it.
    pub source: tauri_plugin_opener::Error,
}

impl From<BrowserError> for CommandError {
    fn from(error: BrowserError) -> Self {
        Self { code: NOT_FROM_THE_DAEMON, message: error.to_string(), field: None }
    }
}

/// The user's browser couldn't open Carpathian's sign-in page. The page only works while the
/// sign-in that made it waits, so the message doesn't offer it to open by hand.
#[derive(Debug, thiserror::Error)]
#[error(
    "Synevyr couldn't open your browser to sign in to Carpathian ({source}). Set a default \
     browser in your system settings, then sign in again."
)]
pub struct SignInBrowserError {
    /// Why the system couldn't open it.
    pub source: tauri_plugin_opener::Error,
}

impl From<SignInBrowserError> for CommandError {
    fn from(error: SignInBrowserError) -> Self {
        Self { code: NOT_FROM_THE_DAEMON, message: error.to_string(), field: None }
    }
}

/// The system's file manager couldn't open a folder.
#[derive(Debug, thiserror::Error)]
#[error(
    "Synevyr couldn't open {} in your file manager ({source}). Open that folder yourself.",
    folder.display()
)]
pub struct FolderError {
    /// The folder, so the user can open it by hand.
    pub folder: PathBuf,
    /// Why the system couldn't open it.
    pub source: tauri_plugin_opener::Error,
}

impl From<FolderError> for CommandError {
    fn from(error: FolderError) -> Self {
        Self { code: NOT_FROM_THE_DAEMON, message: error.to_string(), field: None }
    }
}

/// The system's file picker couldn't open or answer.
#[derive(Debug, thiserror::Error)]
#[error("Synevyr couldn't open the file picker ({0}). Type the program's full path instead.")]
pub struct PickerError(pub String);

/// The picker chooses a local server's program, so its error shows on the field it fills.
impl From<PickerError> for CommandError {
    fn from(error: PickerError) -> Self {
        let field = Some("/server/command".to_owned());
        Self { code: NOT_FROM_THE_DAEMON, message: error.to_string(), field }
    }
}
