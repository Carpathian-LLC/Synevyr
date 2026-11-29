//! The Synevyr desktop app: the console in its own window. It uses the daemon already running
//! for this user, or runs one itself for as long as the window is open.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod commands;
mod error;

use std::sync::Arc;

use synevyr_daemon::KeychainStore;
use synevyr_protocol::Home;
use tauri::{Manager, RunEvent};

use crate::backend::Backend;
use crate::error::AppError;

fn main() -> Result<(), AppError> {
    let app = tauri::Builder::default()
        .setup(|app| {
            let home = Home::discover()?;
            let secrets = Arc::new(KeychainStore::for_home(&home));
            let backend = tauri::async_runtime::block_on(Backend::start(home, secrets))?;
            app.manage(backend);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::runs_its_own_daemon,
            commands::catalog,
            commands::providers,
            commands::add_provider,
            commands::remove_provider,
            commands::models,
            commands::ask,
            commands::workflows,
            commands::save_workflow,
            commands::remove_workflow,
            commands::run_workflow,
            commands::runs,
            commands::run,
            commands::watch_run,
            commands::approve_run,
            commands::cancel_run,
            commands::cancel,
        ])
        .build(tauri::generate_context!())?;
    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            let backend = handle.state::<Backend>();
            tauri::async_runtime::block_on(backend.shut_down());
        }
    });
    Ok(())
}
