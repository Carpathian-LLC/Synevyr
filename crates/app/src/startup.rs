//! What the app does when it can't start: it shows why in the system's own message box, then
//! exits with a failure code. A launch from the Dock, the Start menu or a desktop launcher has
//! no terminal, so without the box Synevyr would close without a word.

#[cfg(test)]
mod tests;

use tauri::{App, Runtime};

use crate::error::AppError;

/// The exit code of a launch that couldn't start.
pub const FAILED: i32 = 1;
/// The message box's title. Its text is the error, which says what to do next.
const TITLE: &str = "Synevyr couldn't start";

/// Runs the startup `steps` on `app`. When one fails, nothing after it runs, its error goes to
/// `show`, and the answer is false, so the caller can exit with [`FAILED`].
pub fn started<R: Runtime>(
    app: &mut App<R>,
    steps: impl FnOnce(&mut App<R>) -> Result<(), AppError>,
    show: impl FnOnce(&str),
) -> bool {
    steps(app).inspect_err(|error| show(&error.to_string())).is_ok()
}

/// Shows `message` in a system alert on macOS or a `MessageBoxW` on Windows, titled
/// [`TITLE`], and waits for the user to close it. Neither needs the event loop, so this works
/// on the main thread before the loop starts or inside one of its callbacks.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn show_box(message: &str) {
    // The box has one button, so its answer says nothing.
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(TITLE)
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

/// Shows `message` in a GTK dialog titled [`TITLE`] and waits for the user to close it. It
/// runs on the main thread, which owns GTK's main context once the window toolkit has started,
/// so the dialog's own loop works before the event loop starts or inside one of its callbacks.
/// With no display for GTK to start on, nothing shows.
#[cfg(target_os = "linux")]
pub fn show_box(message: &str) {
    use gtk::prelude::{DialogExt, GtkWindowExt, MessageDialogExt, WidgetExt};
    if gtk::init().is_err() {
        return;
    }
    let dialog = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Error,
        gtk::ButtonsType::Ok,
        TITLE,
    );
    dialog.set_title(TITLE);
    dialog.set_secondary_text(Some(message));
    // The box has one button, so its answer says nothing.
    let _ = dialog.run();
    dialog.hide();
}
