//! The commands the Carpathian Account card, the Access page and the Apps tab call: sign in
//! through the user's browser, sign out, list the access levels and apply for one, turn
//! remote connect on and off, pair browsers and add Carpathian's models, and check the
//! download of Carpathian's playbooks and skills. The daemon holds every token and key, so
//! none passes through these commands or reaches the window.

#[cfg(test)]
mod tests;

use std::future::pending;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use synevyr_protocol::methods::{
    ACCEPTABLE_USE_POLICY, AccessResult, AccountInfo, AccountResult, ApplyParams,
    CARPATHIAN_SIGN_UP, ConnectResult, ContentStatus, LevelInfo,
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
    let signing = |on_url, abandon| backend.sign_in(request, on_url, abandon);
    through_browser(app, &browser, signing).await
}

/// Turns remote connect on: a second sign-in, through the user's browser as [`sign_in`] is,
/// that lets this computer join the person's Carpathian organization.
#[tauri::command]
pub async fn turn_on_remote_connect<R: Runtime>(
    app: AppHandle<R>,
    backend: State<'_, Backend>,
    browser: State<'_, Browser<R>>,
    request: String,
) -> Result<ConnectResult, CommandError> {
    let signing = |on_url, abandon| backend.connect_turn_on(request, on_url, abandon);
    through_browser(app, &browser, signing).await
}

/// What a sign-in calls with each page to show in the browser.
type ShowPage = Box<dyn FnMut(String) + Send>;

/// Resolves when the browser couldn't open, which cancels the sign-in.
type Abandon = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Runs a sign-in that shows Carpathian's page in the user's browser, opened off the main
/// thread. A browser that won't open cancels it, and the error then names why.
async fn through_browser<R, T, F, S>(
    app: AppHandle<R>,
    browser: &Browser<R>,
    signing: S,
) -> Result<T, CommandError>
where
    R: Runtime,
    F: Future<Output = Result<T, CommandError>>,
    S: FnOnce(ShowPage, Abandon) -> F,
{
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
    let failure = Arc::new(Mutex::new(None));
    let noted = Arc::clone(&failure);
    let abandon = async move {
        match unopened.await {
            Ok(source) => *noted.lock().unwrap_or_else(PoisonError::into_inner) = Some(source),
            // The browser opened, or the sign-in ended first: only the window can stop it now.
            Err(_) => pending().await,
        }
    };
    let signed_in = signing(Box::new(on_url), Box::pin(abandon)).await;
    let failed = failure.lock().unwrap_or_else(PoisonError::into_inner).take();
    match failed {
        Some(source) => Err(SignInBrowserError { source }.into()),
        None => signed_in,
    }
}

/// Where remote connect stands: on or off, its organization, paired browsers and browsers
/// asking to pair.
#[tauri::command]
pub async fn remote_connect(backend: State<'_, Backend>) -> Result<ConnectResult, CommandError> {
    backend.connect_status().await
}

#[tauri::command]
pub async fn turn_off_remote_connect(
    backend: State<'_, Backend>,
) -> Result<ConnectResult, CommandError> {
    backend.connect_turn_off().await
}

/// Pairs the browser asking as `pairing` when `accept`, after the person checked its code, or
/// turns it away.
#[tauri::command]
pub async fn decide_pairing(
    backend: State<'_, Backend>,
    pairing: String,
    accept: bool,
) -> Result<ConnectResult, CommandError> {
    backend.connect_pair_decide(&pairing, accept).await
}

#[tauri::command]
pub async fn unpair_browser(
    backend: State<'_, Backend>,
    peer: String,
) -> Result<ConnectResult, CommandError> {
    backend.connect_unpair(&peer).await
}

/// Adds Carpathian's models to the model list when `on`, or takes them out.
#[tauri::command]
pub async fn carpathian_models(
    backend: State<'_, Backend>,
    on: bool,
) -> Result<ConnectResult, CommandError> {
    backend.connect_models(on).await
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

/// Where the download of the playbooks and skills Carpathian sends stands, for the Carpathian
/// Account card and the sidebar.
#[tauri::command]
pub async fn content_status(backend: State<'_, Backend>) -> Result<ContentStatus, CommandError> {
    backend.content_status().await
}

/// Check Now on the Carpathian Account card: starts a download unless one is running.
#[tauri::command]
pub async fn check_content(backend: State<'_, Backend>) -> Result<ContentStatus, CommandError> {
    backend.refresh_content().await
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

/// Opens Carpathian's sign-up page, which the account card links to, in the user's browser.
/// The window can't name the address, so it can't have this open any other.
#[tauri::command]
pub async fn open_carpathian_sign_up<R: Runtime>(
    app: AppHandle<R>,
    browser: State<'_, Browser<R>>,
) -> Result<(), CommandError> {
    open_page(app, &browser, CARPATHIAN_SIGN_UP).await
}
