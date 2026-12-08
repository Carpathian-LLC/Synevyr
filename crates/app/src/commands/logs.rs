//! The command the Logs card in Settings calls: open the folder that holds the model log and
//! the daemon log in the system's file manager, so nobody needs a terminal to find them.

#[cfg(test)]
mod tests;

use std::path::Path;

use synevyr_protocol::Home;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_opener::OpenerExt;

use super::off_the_main_thread;
use crate::error::{CommandError, FolderError};

/// How a command opens a folder in the system's file manager. The app manages the default,
/// which hands the folder to the opener plugin; a test manages one that records the call
/// instead, so no test opens a window on the desktop.
pub struct FileManager<R: Runtime>(
    pub fn(&AppHandle<R>, &Path) -> Result<(), tauri_plugin_opener::Error>,
);

impl<R: Runtime> Default for FileManager<R> {
    fn default() -> Self {
        Self(open_in_file_manager)
    }
}

/// Opens `folder` in the system's file manager: Finder on macOS, File Explorer on Windows, and
/// the one `xdg-open` picks on Linux.
fn open_in_file_manager<R: Runtime>(
    app: &AppHandle<R>,
    folder: &Path,
) -> Result<(), tauri_plugin_opener::Error> {
    app.opener().open_path(folder.to_string_lossy(), None::<&str>)
}

/// Opens the home folder, where both logs live, in the system's file manager. The window
/// can't name the folder, so it can't have this command open any other. The call waits on the
/// system, so it runs off the main thread and the window keeps responding meanwhile.
#[tauri::command]
pub async fn open_logs_folder<R: Runtime>(
    app: AppHandle<R>,
    home: State<'_, Home>,
    file_manager: State<'_, FileManager<R>>,
) -> Result<(), CommandError> {
    let (open, folder) = (file_manager.0, home.root().to_owned());
    let opening = folder.clone();
    let opened = off_the_main_thread(move || open(&app, &opening)).await;
    Ok(opened.map_err(|source| FolderError { folder, source })?)
}
