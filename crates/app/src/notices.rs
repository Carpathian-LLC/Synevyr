//! What hooks tell the person, shown as system notifications on macOS, Windows and Linux. The
//! app watches for them while it's open, in the window or in the menu bar or tray; with the app
//! quit, a hook's notice reaches no one.

use std::time::Duration;

use synevyr_protocol::methods::HookNotice;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::backend::Backend;

/// How long the app waits to watch again once the daemon stops serving the watch, as when a
/// `synevyr daemon` run in a terminal is closed.
const RETRY: Duration = Duration::from_secs(5);

/// The title every notice shows under.
const TITLE: &str = "Synevyr";

/// Watches hook notices for as long as the app runs and shows each one.
pub fn follow_hooks<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let backend = app.state::<Backend>();
            let ended = backend.watch_hooks(|notice| notify_person(&app, notice)).await;
            tracing::info!(code = ended.code, "the watch for hook notices ended; watching again");
            tokio::time::sleep(RETRY).await;
        }
    });
}

/// Shows `notice` as a system notification.
fn notify_person<R: Runtime>(app: &AppHandle<R>, notice: &HookNotice) {
    let shown = app.notification().builder().title(TITLE).body(&notice.text).show();
    if let Err(error) = shown {
        tracing::warn!(%error, hook = notice.hook, "a hook's notice couldn't be shown");
    }
}
