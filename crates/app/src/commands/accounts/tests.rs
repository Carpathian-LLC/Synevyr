use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ACCEPTABLE_USE_POLICY, CARPATHIAN_SIGN_UP, MAX_APPLICATION_NAME_CHARS,
    MAX_APPLICATION_TEXT_CHARS,
};
use synevyr_testkit::{FakeBrowser, FakeCarpathian, TestDaemon};
use tauri::async_runtime::block_on;
use tauri::test::{MockRuntime, mock_builder};
use tauri::{AppHandle, Manager, WebviewWindow};

use super::super::tests::{CONSOLE_API, console_on, invoke, main_window};
use crate::backend::Backend;
use crate::navigation::Browser;

/// The id the window gives the sign-in it starts, which its Stop names.
const REQUEST: &str = "sign-in-1";

/// How long a download from the fake Carpathian may take before a test gives up on it.
const SETTLE: Duration = Duration::from_secs(10);

/// A browser where the person allows the sign-in, which sends the test the thread it ran on.
#[expect(clippy::unnecessary_wraps, reason = "a `Browser` is a function that returns a Result")]
fn allowing(app: &AppHandle<MockRuntime>, url: &str) -> Result<(), tauri_plugin_opener::Error> {
    app.state::<Sender<ThreadId>>().send(thread::current().id()).unwrap();
    let carpathian = app.state::<Arc<FakeCarpathian>>();
    assert_eq!(block_on(carpathian.approve(url)).unwrap(), 200);
    Ok(())
}

/// A browser the system can't open.
fn missing(_: &AppHandle<MockRuntime>, _: &str) -> Result<(), tauri_plugin_opener::Error> {
    Err(tauri_plugin_opener::Error::Io(io::Error::other("no browser is set")))
}

/// A browser that opens, where the person presses the window's Stop instead of signing in.
#[expect(clippy::unnecessary_wraps, reason = "a `Browser` is a function that returns a Result")]
fn stopping(app: &AppHandle<MockRuntime>, _: &str) -> Result<(), tauri_plugin_opener::Error> {
    app.state::<Backend>().cancel(REQUEST);
    Ok(())
}

/// A mock main window whose commands reach a daemon at a fake Carpathian and open pages with
/// `browser`, with the daemon, the fake, and where the browser's threads arrive.
fn signing_console(
    browser: fn(&AppHandle<MockRuntime>, &str) -> Result<(), tauri_plugin_opener::Error>,
) -> (WebviewWindow<MockRuntime>, TestDaemon, Arc<FakeCarpathian>, mpsc::Receiver<ThreadId>) {
    let carpathian = Arc::new(block_on(FakeCarpathian::start()).unwrap());
    let daemon = block_on(TestDaemon::start_with_carpathian(carpathian.issuer())).unwrap();
    let (sent, threads) = mpsc::channel::<ThreadId>();
    let builder = mock_builder().manage(Browser(browser)).manage(Arc::clone(&carpathian));
    let window = console_on(&daemon, builder.manage(sent));
    (window, daemon, carpathian, threads)
}

#[test]
fn sign_in_opens_the_page_off_the_window_s_thread_and_answers_with_the_account() {
    let (window, _daemon, carpathian, threads) = signing_console(allowing);
    let account = invoke(&window, "sign_in", json!({ "request": REQUEST })).unwrap();
    assert_eq!(account, json!({ "name": "Ada Lovelace", "email": "ada@example.com" }));
    assert_ne!(threads.recv().unwrap(), thread::current().id());
    let status = invoke(&window, "account_status", json!({})).unwrap();
    assert_eq!(status["signed_in"], true);
    carpathian.assert_no_token(&(account, status));
}

#[test]
fn sign_in_where_the_browser_won_t_open_says_so_and_stops_waiting() {
    let (window, _daemon, _carpathian, _threads) = signing_console(missing);
    let error = invoke(&window, "sign_in", json!({ "request": REQUEST })).unwrap_err();
    let message = "Synevyr couldn't open your browser to sign in to Carpathian (no browser is \
                   set). Set a default browser in your system settings, then sign in again.";
    assert_eq!(error["message"], message);
    let status = invoke(&window, "account_status", json!({})).unwrap();
    assert_eq!(status["signed_in"], false);
}

#[test]
fn sign_in_stopped_from_the_window_ends_cancelled() {
    let (window, _daemon, _carpathian, _threads) = signing_console(stopping);
    let error = invoke(&window, "sign_in", json!({ "request": REQUEST })).unwrap_err();
    assert_eq!(error["code"], synevyr_protocol::ErrorCode::CANCELLED.0);
}

#[test]
fn access_apply_and_sign_out_reach_the_daemon_and_carpathian() {
    let (window, _daemon, carpathian, _threads) = signing_console(allowing);
    invoke(&window, "sign_in", json!({ "request": REQUEST })).unwrap();
    let application = json!({
        "level": "red-team",
        "organization": "Analytical Engines Ltd",
        "role": "Security engineer",
        "intended_use": "Assess our own staging network.",
        "scope": "10.0.0.0/24, which we own.",
        "authorized_only": true,
        "accepts_policy": true,
    });
    let level = invoke(&window, "apply_for_level", json!({ "application": application })).unwrap();
    assert_eq!((&level["id"], &level["status"]), (&json!("red-team"), &json!("pending")));
    let access = invoke(&window, "access", json!({})).unwrap();
    assert_eq!(access["levels"][2]["status"], "pending");
    invoke(&window, "sign_out", json!({})).unwrap();
    assert_eq!(carpathian.revoked().len(), 1);
    let status = invoke(&window, "account_status", json!({})).unwrap();
    assert_eq!(status["signed_in"], false);
    carpathian.assert_no_token(&(level, access));
}

#[test]
fn turn_on_remote_connect_opens_the_page_off_the_window_s_thread_and_joins_the_organization() {
    let (window, _daemon, carpathian, threads) = signing_console(allowing);
    let on = invoke(&window, "turn_on_remote_connect", json!({ "request": REQUEST })).unwrap();
    assert_eq!((&on["on"], &on["organization"]), (&json!(true), &json!("Analytical Engines")));
    assert_ne!(threads.recv().unwrap(), thread::current().id());
    block_on(carpathian.wait_for_relay(1));
    assert_ne!(carpathian.app(), None);
    let status = invoke(&window, "remote_connect", json!({})).unwrap();
    assert_eq!(status["on"], true);
    carpathian.assert_no_token(&(on, status));
}

#[test]
fn turn_on_remote_connect_where_the_browser_won_t_open_says_so_and_stays_off() {
    let (window, _daemon, carpathian, _threads) = signing_console(missing);
    let error = invoke(&window, "turn_on_remote_connect", json!({ "request": REQUEST }));
    let message = error.unwrap_err()["message"].as_str().unwrap_or_default().to_owned();
    assert!(message.starts_with("Synevyr couldn't open your browser"), "{message}");
    let status = invoke(&window, "remote_connect", json!({})).unwrap();
    assert_eq!(status["on"], false);
    assert_eq!(carpathian.app(), None);
}

#[test]
fn remote_connect_pairs_unpairs_and_turns_off_from_the_window() {
    let (window, _daemon, carpathian, _threads) = signing_console(allowing);
    invoke(&window, "turn_on_remote_connect", json!({ "request": REQUEST })).unwrap();
    block_on(carpathian.wait_for_relay(1));
    let browser = FakeBrowser::new("browser-1").unwrap();
    let code = block_on(browser.pair(&carpathian, "pairing-1", "Laptop")).unwrap();
    let waiting = invoke(&window, "remote_connect", json!({})).unwrap();
    assert_eq!(waiting["pairings"][0]["code"], json!(code));
    let pairing = json!({ "pairing": "pairing-1", "accept": true });
    let paired = invoke(&window, "decide_pairing", pairing).unwrap();
    assert_eq!(paired["peers"][0]["name"], "Laptop");
    assert_eq!(block_on(browser.decision(&carpathian)).unwrap(), "accept");
    let unpaired = invoke(&window, "unpair_browser", json!({ "peer": "browser-1" })).unwrap();
    assert_eq!(unpaired["peers"], json!([]));
    let off = invoke(&window, "turn_off_remote_connect", json!({})).unwrap();
    assert_eq!(off["on"], false);
    assert_eq!(carpathian.app(), None);
}

#[test]
fn carpathian_models_from_the_window_add_carpathian_s_models_and_take_them_out() {
    let (window, _daemon, carpathian, _threads) = signing_console(allowing);
    invoke(&window, "turn_on_remote_connect", json!({ "request": REQUEST })).unwrap();
    let on = invoke(&window, "carpathian_models", json!({ "on": true })).unwrap();
    assert_eq!(on["models"], true);
    let off = invoke(&window, "carpathian_models", json!({ "on": false })).unwrap();
    assert_eq!(off["models"], false);
    assert_eq!(carpathian.ai_key(), None);
}

/// The content status the window reads once no download runs.
fn settled_content(window: &WebviewWindow<MockRuntime>) -> Value {
    let deadline = Instant::now() + SETTLE;
    loop {
        let status = invoke(window, "content_status", json!({})).unwrap();
        if status["state"] != "downloading" || Instant::now() > deadline {
            return status;
        }
        thread::yield_now();
    }
}

#[test]
fn check_content_from_the_window_is_refused_signed_out_and_downloads_once_signed_in() {
    let (window, _daemon, carpathian, _threads) = signing_console(allowing);
    let before = invoke(&window, "content_status", json!({})).unwrap();
    assert_eq!(before, json!({ "state": "not_downloaded" }));
    let refused = invoke(&window, "check_content", json!({})).unwrap_err();
    assert_eq!(refused["code"], ErrorCode::NOT_SIGNED_IN.0);
    carpathian.approve_level("defense-team");
    invoke(&window, "sign_in", json!({ "request": REQUEST })).unwrap();
    let checked = invoke(&window, "check_content", json!({})).unwrap();
    assert_eq!(checked, json!({ "state": "downloading" }));
    let settled = settled_content(&window);
    assert_eq!((&settled["state"], &settled["playbooks"]), (&json!("up_to_date"), &json!(1)));
    assert_eq!(settled["skills"], 2);
}

/// A browser that opens nothing and sends the test the address it was given.
#[expect(clippy::unnecessary_wraps, reason = "a `Browser` is a function that returns a Result")]
fn recording(
    app: &AppHandle<MockRuntime>,
    address: &str,
) -> Result<(), tauri_plugin_opener::Error> {
    app.state::<Sender<String>>().send(address.to_owned()).unwrap();
    Ok(())
}

#[test]
fn open_acceptable_use_policy_opens_carpathian_s_policy_and_nothing_else() {
    let (sent, opened) = mpsc::channel::<String>();
    let builder = mock_builder().manage(Browser(recording)).manage(sent);
    let app = builder.invoke_handler(tauri::generate_handler![super::open_acceptable_use_policy]);
    let window = main_window(app);
    invoke(&window, "open_acceptable_use_policy", json!({ "address": "https://example.com" }))
        .unwrap();
    assert_eq!(opened.recv().unwrap(), ACCEPTABLE_USE_POLICY);
}

#[test]
fn open_carpathian_sign_up_opens_the_sign_up_page_for_synevyr_and_nothing_else() {
    let (sent, opened) = mpsc::channel::<String>();
    let builder = mock_builder().manage(Browser(recording)).manage(sent);
    let app = builder.invoke_handler(tauri::generate_handler![super::open_carpathian_sign_up]);
    let window = main_window(app);
    invoke(&window, "open_carpathian_sign_up", json!({ "address": "https://example.com" }))
        .unwrap();
    assert_eq!(opened.recv().unwrap(), "https://carpathian.ai/signup?service=synevyr");
}

#[test]
fn carpathian_sign_up_is_the_address_the_console_link_shows() {
    let address = format!("export const CARPATHIAN_SIGN_UP = \"{CARPATHIAN_SIGN_UP}\";");
    assert!(CONSOLE_API.contains(&address));
}

#[test]
fn acceptable_use_policy_is_the_address_the_console_link_shows() {
    let address = format!("export const ACCEPTABLE_USE_POLICY = \"{ACCEPTABLE_USE_POLICY}\";");
    assert!(CONSOLE_API.contains(&address));
}

#[test]
fn application_lengths_the_console_hints_are_the_ones_the_daemon_keeps() {
    let name = format!("export const MAX_APPLICATION_NAME_CHARS = {MAX_APPLICATION_NAME_CHARS};");
    let text = format!("export const MAX_APPLICATION_TEXT_CHARS = {MAX_APPLICATION_TEXT_CHARS};");
    assert!(CONSOLE_API.contains(&name) && CONSOLE_API.contains(&text));
}
