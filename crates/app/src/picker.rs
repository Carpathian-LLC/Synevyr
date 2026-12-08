//! The system's file picker, which chooses the program an integration's local server runs, so
//! nobody has to type its path.
//!
//! macOS and Windows show it through rfd from one of Tauri's blocking threads: rfd hands the
//! macOS open panel to the main thread itself, and a Windows file dialog runs on any thread.
//! Linux shows a GTK file chooser on the main thread, with the GTK the window toolkit already
//! runs, for the reason `Cargo.toml` gives beside rfd.

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use synevyr_client::ClientError;
use tauri::{Runtime, WebviewWindow};

use crate::error::{CommandError, PickerError};

/// The picker's title.
const TITLE: &str = "Choose the Server's Program";

/// Shows the picker over `window` and waits for the user. Gives the full path of the file they
/// chose, or `None` when they closed the picker.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub async fn pick_program<R: Runtime>(
    window: WebviewWindow<R>,
) -> Result<Option<String>, CommandError> {
    let dialog = rfd::FileDialog::new().set_title(TITLE).set_parent(&window);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.pick_file()).await;
    let picked = picked.map_err(|error| PickerError(error.to_string()))?;
    Ok(chosen(picked)?)
}

/// Shows the picker over `window` and waits for the user. Gives the full path of the file they
/// chose, or `None` when they closed the picker.
#[cfg(target_os = "linux")]
pub async fn pick_program<R: Runtime>(
    window: WebviewWindow<R>,
) -> Result<Option<String>, CommandError> {
    let (send, picked) = tokio::sync::oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            // The command stops waiting only when the window has gone, and then nobody's asking.
            let _ = send.send(pick_in_gtk(parent.gtk_window().ok().as_ref()));
        })
        .map_err(|error| PickerError(error.to_string()))?;
    let picked = picked.await.map_err(|error| PickerError(error.to_string()))?;
    Ok(chosen(picked)?)
}

/// Shows a GTK file chooser over `parent` and waits for the user. Runs on the main thread.
#[cfg(target_os = "linux")]
fn pick_in_gtk(parent: Option<&gtk::ApplicationWindow>) -> Option<PathBuf> {
    use gtk::prelude::{DialogExt, FileChooserExt, GtkWindowExt};
    let dialog = gtk::FileChooserDialog::with_buttons(
        Some(TITLE),
        parent,
        gtk::FileChooserAction::Open,
        &[("Cancel", gtk::ResponseType::Cancel), ("Choose", gtk::ResponseType::Accept)],
    );
    let picked = (dialog.run() == gtk::ResponseType::Accept).then(|| dialog.filename()).flatten();
    dialog.close();
    picked
}

/// The file the user picked, as text the protocol can carry, or `None` when they picked none.
fn chosen(picked: Option<PathBuf>) -> Result<Option<String>, ClientError> {
    picked
        .map(|path| {
            let text = path.into_os_string().into_string();
            text.map_err(|path| ClientError::NotUnicode { path: path.into() })
        })
        .transpose()
}
