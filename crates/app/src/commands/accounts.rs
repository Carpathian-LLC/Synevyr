//! The commands the Carpathian Account card and the Access page call: sign in through the
//! user's browser, sign out, list the access levels and apply for one. The daemon holds every
//! token, so none passes through these commands or reaches the window.

#[cfg(test)]
mod tests;

use std::future::pending;
use std::sync::{Mutex, PoisonError};

use synevyr_protocol::methods::{
    ACCEPTABLE_USE_POLICY, AccessResult, AccountInfo, AccountResult, ApplyParams, LevelInfo,
};
use tauri::{AppHandle, Runtime, State};
use tokio::sync::oneshot;

use super::{off_the_main_thread, open_page};
use crate::backend::Backend;
use crate::error::{CommandError, SignInBrowserError};
use crate::navigation::Browser;

#[tauri::command]
pub async fn account_status(backend: State<'_, Backend>) -> Result<AccountResult, CommandError> {
    backend.account_status().await
}

/// Signs in to Carpathian: opens its sign-in page in the user's browser, off the main thread,
/// and waits until the browser sends them back. The window's Stop for `request` cancels it,
/// and so does a browser that won't open, which the error then names.
#[tauri::command]
pub async fn sign_in<R: Runtime>(
    app: AppHandle<R>,
    backend: State<'_, Backend>,
    browser: State<'_, Browser<R>>,
    request: String,
) -> Result<AccountInfo, CommandError> {
    let open = browser.0;
    let (failed, unopened) = oneshot::channel();
    let mut failed = Some(failed);
    let on_url = move |url: String| {
        let (app, failed) = (app.clone(), failed.take());
        tauri::async_runtime::spawn(async move {
            let opened = off_the_main_thread(move || open(&app, &url)).await;
            if let (Err(source), Some(failed)) = (opened, failed) {
                // A sign-in that already ended has no use for the reason.
                let _ = failed.send(source);
            }
        });
    };
    let failure = Mutex::new(None);
    let abandon = async {
        match unopened.await {
            Ok(source) => *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(source),
            // The browser opened, or the sign-in ended first: only the window can stop it now.
            Err(_) => pending().await,
        }
    };
    let signed_in = backend.sign_in(request, on_url, abandon).await;
    match failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
        Some(source) => Err(SignInBrowserError { source }.into()),
        None => signed_in,
    }
}

#[tauri::command]
pub async fn sign_out(backend: State<'_, Backend>) -> Result<(), CommandError> {
    backend.sign_out().await
}

/// Every access level, with where the person stands on each, for the Access page.
#[tauri::command]
pub async fn access(backend: State<'_, Backend>) -> Result<AccessResult, CommandError> {
    backend.access().await
}

#[tauri::command]
pub async fn apply_for_level(
    backend: State<'_, Backend>,
    application: ApplyParams,
) -> Result<LevelInfo, CommandError> {
    backend.apply_for_level(&application).await
}

/// Opens Carpathian's acceptable-use policy, which the application form links to, in the
/// user's browser. The window can't name the address, so it can't have this open any other.
#[tauri::command]
pub async fn open_acceptable_use_policy<R: Runtime>(
    app: AppHandle<R>,
    browser: State<'_, Browser<R>>,
) -> Result<(), CommandError> {
    open_page(app, &browser, ACCEPTABLE_USE_POLICY).await
}
