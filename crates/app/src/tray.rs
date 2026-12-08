//! The Synevyr icon in the macOS menu bar or the Windows and Linux system tray. It's how the
//! window comes back after it's closed, and how the app quits. `tauri.conf.json` declares the
//! icon, so the Tauri CLI packs the tray library into the Linux installers. This module gives it
//! its menu and clicks, and on macOS swaps the color mark for a template the menu bar can recolor.

#[cfg(test)]
mod tests;

use tauri::menu::{Menu, MenuItem};
use tauri::{App, Runtime};

use crate::error::AppError;
use crate::window;

/// The icon's id, as `tauri.conf.json` declares it under `app.trayIcon`.
const ICON: &str = "synevyr";
/// The menu item that shows the window.
const OPEN: &str = "open";
/// The menu item that quits the app.
const QUIT: &str = "quit";

/// The mark's silhouette in black. macOS draws a template from its shape alone, in the menu bar's
/// own color, so it reads on light and dark bars.
#[cfg(any(target_os = "macos", test))]
fn template_icon() -> tauri::image::Image<'static> {
    tauri::include_image!("icons/tray-template.png")
}

/// Gives the menu bar or tray icon its menu to open or quit, and its clicks.
///
/// # Errors
///
/// Fails when the config declares no icon, or the system refuses its menu.
pub fn place_icon<R: Runtime>(app: &App<R>) -> Result<(), AppError> {
    let tray = app.tray_by_id(ICON).ok_or(AppError::NoTrayIcon(ICON))?;
    // Windows and Linux trays keep the color mark the config names; they have no templates.
    #[cfg(target_os = "macos")]
    tray.set_icon_templated(Some(template_icon()))?;
    let open = MenuItem::with_id(app, OPEN, "Open Synevyr", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit Synevyr", true, None::<&str>)?;
    tray.set_menu(Some(Menu::with_items(app, &[&open, &quit])?))?;
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        OPEN => window::show(app),
        QUIT => app.exit(0),
        _ => {}
    });
    // A menu bar icon opens its menu on a click. A Windows tray icon keeps the menu for a right
    // click and shows the window on a left one. Linux tray icons send no clicks, so there the
    // menu opens on a click and Open Synevyr shows the window.
    #[cfg(not(target_os = "macos"))]
    {
        use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
        tray.set_show_menu_on_left_click(false)?;
        tray.on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(tray.app_handle());
            }
        });
    }
    Ok(())
}
