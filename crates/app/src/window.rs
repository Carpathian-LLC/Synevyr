//! The main window's lifetime. Closing it only hides it, so Synevyr keeps serving agents in
//! the background until the user quits.

#[cfg(test)]
mod tests;

use std::ffi::OsString;

use tauri::{App, AppHandle, Manager, RunEvent, Runtime, WebviewWindowBuilder, WindowEvent};

use crate::error::AppError;

/// The flag the login item starts the app with, so it opens with no window.
pub const BACKGROUND: &str = "--background";
/// The label of the one window, as `tauri.conf.json` names it.
pub const MAIN: &str = "main";

/// Builds the main window from its entry in `tauri.conf.json`, hidden until [`show`]. The
/// config sets `"create": false`, since Tauri panics inside its own setup when a window it
/// builds won't open, and built here a failure is a startup error the app can show.
///
/// # Errors
///
/// Fails when the config declares no main window, or the system won't open it.
pub fn build_main<R: Runtime>(app: &App<R>) -> Result<(), AppError> {
    let config = app.config().app.windows.iter().find(|window| window.label == MAIN);
    let config = config.ok_or(AppError::NoWindow(MAIN))?;
    WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
    Ok(())
}

/// Whether this launch came from the login item, judged by the process arguments. They're read
/// as the system passed them, since an argument that isn't Unicode is no reason to stop.
pub fn is_background_launch(args: impl IntoIterator<Item = OsString>) -> bool {
    args.into_iter().any(|arg| arg == BACKGROUND)
}

/// Brings the main window back and to the front.
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        // A window the system won't raise leaves the app running in the tray, as it was.
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Hides the main window when it's closed instead of closing it, and on macOS shows it again
/// when the Dock icon is clicked.
pub fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    if let RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } =
        event
        && label == MAIN
    {
        api.prevent_close();
        if let Some(window) = app.get_webview_window(MAIN) {
            // A window the system won't hide stays open, and the app runs on either way.
            let _ = window.hide();
        }
    }
    #[cfg(target_os = "macos")]
    if let RunEvent::Reopen { .. } = event {
        show(app);
    }
}
