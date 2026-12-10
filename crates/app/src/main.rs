//! The Synevyr desktop app: the console in its own window. It uses the daemon already running
//! for this user, or runs one itself until the app quits. Closing the window leaves the app in
//! the menu bar or tray, so agents can still reach the daemon.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod commands;
mod error;
mod login;
mod navigation;
mod notices;
mod picker;
mod shell;
mod startup;
mod tray;
mod window;

use std::sync::Arc;

use synevyr_daemon::{DaemonLog, KeychainStore, PythonRuntime};
use synevyr_protocol::Home;
use tauri::{App, Manager, RunEvent};

use crate::backend::Backend;
use crate::error::AppError;
use crate::login::Launcher;

fn main() -> Result<(), AppError> {
    let builder = tauri::Builder::default();
    // Opening Synevyr again shows the copy already running. macOS does this for every app.
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| window::show(app)));
    // The opener sends a link to the user's browser. Its own commands stay out of the window's
    // capability, and its script that opens any clicked link is off, so the window opens only
    // what the app's commands name, and the web pages the navigation guard turns away.
    let opener = tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build();
    let context = tauri::generate_context!();
    let guard = navigation::guard(navigation::Console::of_this_build(context.config()));
    let app = builder
        .plugin(opener)
        .plugin(guard)
        // Shows what a hook tells the person. Only the app's own code calls it, so its commands
        // stay out of the window's capability.
        .plugin(tauri_plugin_notification::init())
        .manage(navigation::Browser::<tauri::Wry>::default())
        .manage(commands::logs::FileManager::<tauri::Wry>::default())
        .manage(shell::Shell::of_this_user())
        // An error returned here would make Tauri panic, so a failed step is shown in a message
        // box instead, and the app exits once the event loop takes the request.
        .setup(|app| {
            if !startup::started(app, set_up, startup::show_box) {
                app.handle().exit(startup::FAILED);
            }
            Ok(())
        })
        .invoke_handler(commands::handler())
        .build(context)
        .map_err(AppError::from)
        .inspect_err(|error| startup::show_box(&error.to_string()))?;
    app.run(|handle, event| {
        window::on_run_event(handle, &event);
        // A launch that couldn't start may have no backend to stop.
        if let RunEvent::Exit = event
            && let Some(backend) = handle.try_state::<Backend>()
        {
            tauri::async_runtime::block_on(backend.shut_down());
        }
        // The process ends without dropping managed state, so the log writes the lines still
        // waiting here, after the daemon's shutdown has logged its own.
        if let RunEvent::Exit = event
            && let Some(log) = handle.try_state::<DaemonLog>()
        {
            log.flush();
        }
    });
    Ok(())
}

/// Everything the app sets up before the user sees it: the main window, the daemon, the login
/// item and the tray icon, then the window shown unless the login item started the app.
fn set_up(app: &mut App) -> Result<(), AppError> {
    window::build_main(app)?;
    let home = Home::discover()?;
    let secrets = Arc::new(KeychainStore::for_home(&home));
    // Installed before a daemon binds, so it keeps what binding warns about, and started once
    // one, this app's or another's, has made the home folder private.
    let log = DaemonLog::install(&home);
    // Without its resource folder the app opens all the same, and a call that runs code says
    // the runtime is missing.
    let resources = app.path().resource_dir().unwrap_or_default();
    let python = PythonRuntime::shipped_in(&resources, &home);
    let backend = tauri::async_runtime::block_on(Backend::start(home.clone(), secrets, python))?;
    app.manage(backend);
    notices::follow_hooks(app.handle());
    log.start();
    app.manage(log);
    app.manage(home);
    // Without a launcher the app opens all the same, and Settings shows Open at login as
    // unavailable, with the reason.
    let launcher = Launcher::from(login::launcher(app));
    // A development build leaves the login item on the copy the user installed.
    if !cfg!(debug_assertions)
        && let Ok(launcher) = launcher.available()
    {
        // The app opens anyway, and Settings shows the switch as the system has it.
        let _ = login::follow_this_copy(launcher);
    }
    app.manage(launcher);
    tray::place_icon(app)?;
    if !window::is_background_launch(std::env::args_os()) {
        window::show(app.handle());
    }
    Ok(())
}
