use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use tauri::plugin::Plugin;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::utils::config::{Config, WindowConfig};
use tauri::{AppHandle, Url, WebviewUrl, WebviewWindowBuilder};

use super::{Console, Destination, destination, guard_opening_with};
use crate::window::MAIN;

/// The dev server `tauri.conf.json` names as `build.devUrl`.
const DEV_SERVER: &str = "http://localhost:5173";
/// How long a browser call the guard starts waits for the test to let it go on. Only a guard
/// that holds the navigation until the call returns ever waits this long.
const WAIT: Duration = Duration::from_secs(5);

fn address(text: &str) -> Url {
    Url::parse(text).unwrap()
}

fn dev_server() -> Console {
    Console::DevServer(address(DEV_SERVER))
}

const WINDOWS_HTTP: Console = Console::TauriLocalhost { https: false };
const WINDOWS_HTTPS: Console = Console::TauriLocalhost { https: true };

#[test]
fn destination_of_the_bundle_on_macos_and_linux_is_the_window() {
    let page = address("tauri://localhost/index.html");
    assert_eq!(destination(&page, &Console::TauriScheme), Destination::Window);
}

#[test]
fn destination_of_the_bundle_on_windows_is_the_window() {
    let page = address("http://tauri.localhost/");
    assert_eq!(destination(&page, &WINDOWS_HTTP), Destination::Window);
}

#[test]
fn destination_of_the_bundle_on_windows_over_https_is_the_window() {
    let page = address("https://tauri.localhost/");
    assert_eq!(destination(&page, &WINDOWS_HTTPS), Destination::Window);
}

#[test]
fn destination_of_the_dev_server_is_the_window() {
    let page = address("http://localhost:5173/index.html");
    assert_eq!(destination(&page, &dev_server()), Destination::Window);
}

#[test]
fn destination_of_carpathian_ai_from_the_bundle_is_the_browser() {
    let page = address("https://carpathian.ai/synevyr");
    assert_eq!(destination(&page, &Console::TauriScheme), Destination::Browser);
}

#[test]
fn destination_of_carpathian_ai_from_the_dev_server_is_the_browser() {
    let page = address("https://carpathian.ai/synevyr");
    assert_eq!(destination(&page, &dev_server()), Destination::Browser);
}

#[test]
fn destination_of_a_host_that_starts_like_the_bundle_is_the_browser() {
    let page = address("https://tauri.localhost.example.com/");
    assert_eq!(destination(&page, &WINDOWS_HTTPS), Destination::Browser);
}

#[test]
fn destination_of_a_host_that_starts_like_the_bundle_on_tauri_scheme_is_refused() {
    let page = address("tauri://localhost.example.com/");
    assert_eq!(destination(&page, &Console::TauriScheme), Destination::Refused);
}

#[test]
fn destination_of_another_localhost_port_is_the_browser() {
    let page = address("http://localhost:3000/");
    assert_eq!(destination(&page, &dev_server()), Destination::Browser);
}

#[test]
fn destination_of_the_bundle_host_on_another_port_is_the_browser() {
    let page = address("http://tauri.localhost:8080/");
    assert_eq!(destination(&page, &WINDOWS_HTTP), Destination::Browser);
}

/// Windows serves the bundle on one scheme only; the other reaches whatever listens on the
/// machine's own port.
#[test]
fn destination_of_the_bundle_host_on_the_scheme_windows_does_not_serve_is_the_browser() {
    let page = address("https://tauri.localhost/");
    assert_eq!(destination(&page, &WINDOWS_HTTP), Destination::Browser);
}

/// On macOS and Linux nothing in the app serves `tauri.localhost`, so it's the network's.
#[test]
fn destination_of_the_windows_bundle_address_on_macos_and_linux_is_the_browser() {
    let page = address("http://tauri.localhost/");
    assert_eq!(destination(&page, &Console::TauriScheme), Destination::Browser);
}

#[test]
fn destination_of_the_bundle_in_a_dev_build_is_refused() {
    let page = address("tauri://localhost/");
    assert_eq!(destination(&page, &dev_server()), Destination::Refused);
}

#[test]
fn destination_of_a_file_is_refused() {
    let page = address("file:///etc/passwd");
    assert_eq!(destination(&page, &Console::TauriScheme), Destination::Refused);
}

#[test]
fn destination_of_a_data_address_is_refused() {
    let page = address("data:text/html,<h1>not the console</h1>");
    assert_eq!(destination(&page, &Console::TauriScheme), Destination::Refused);
}

#[test]
fn destination_of_a_script_address_is_refused() {
    let page = address("javascript:alert(1)");
    assert_eq!(destination(&page, &dev_server()), Destination::Refused);
}

/// A config whose dev server is [`DEV_SERVER`] and whose main window has `use_https_scheme`.
fn config(dev_url: Option<&str>, use_https_scheme: bool) -> Config {
    let mut config = Config::default();
    config.build.dev_url = dev_url.map(address);
    config.app.windows =
        vec![WindowConfig { label: MAIN.to_owned(), use_https_scheme, ..WindowConfig::default() }];
    config
}

#[test]
fn console_of_a_dev_build_is_the_dev_server() {
    let console = Console::of_build(&config(Some(DEV_SERVER), false), true, false);
    assert_eq!(console, dev_server());
}

/// Tauri loads the bundle when a dev build names no dev server.
#[test]
fn console_of_a_dev_build_with_no_dev_server_is_the_bundle() {
    let console = Console::of_build(&config(None, false), true, false);
    assert_eq!(console, Console::TauriScheme);
}

#[test]
fn console_of_a_built_app_on_macos_and_linux_is_the_tauri_scheme() {
    let console = Console::of_build(&config(Some(DEV_SERVER), false), false, false);
    assert_eq!(console, Console::TauriScheme);
}

#[test]
fn console_of_a_built_app_on_windows_is_tauri_localhost_over_http() {
    let console = Console::of_build(&config(Some(DEV_SERVER), false), false, true);
    assert_eq!(console, WINDOWS_HTTP);
}

#[test]
fn console_of_a_built_app_on_windows_whose_window_asks_for_https_is_tauri_localhost_over_https() {
    let console = Console::of_build(&config(Some(DEV_SERVER), true), false, true);
    assert_eq!(console, WINDOWS_HTTPS);
}

/// The guard keeps every window on one console, the main window's.
#[test]
fn console_of_a_built_app_on_windows_follows_the_main_window_not_another() {
    let mut config = config(Some(DEV_SERVER), false);
    let other =
        WindowConfig { label: "other".to_owned(), use_https_scheme: true, ..Default::default() };
    config.app.windows.push(other);
    let console = Console::of_build(&config, false, true);
    assert_eq!(console, WINDOWS_HTTP);
}

/// Asks a guard that sends web pages to `open` about `page`, the way Tauri does before a mock
/// main window navigates, and returns whether the window may load it. The guard is gone when
/// this returns, so a channel `open` sends on closes once every call the guard started is done.
fn ask_guard(
    page: &str,
    open: impl Fn(&AppHandle<MockRuntime>, &Url) + Clone + Send + 'static,
) -> bool {
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let window = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build().unwrap();
    let mut plugin = guard_opening_with(dev_server(), open);
    plugin.on_navigation(window.as_ref(), &address(page))
}

/// Asks the guard about `page`. Returns whether the window may load it, and the addresses the
/// guard sent to the browser.
fn navigate(page: &str) -> (bool, Vec<String>) {
    let (sent, received) = mpsc::channel();
    let allowed = ask_guard(page, move |_, address: &Url| sent.send(address.to_string()).unwrap());
    (allowed, received.iter().collect())
}

/// The webview holds the navigation until the guard answers, and Tauri keeps every plugin
/// locked meanwhile, so a guard that waited on the browser would freeze the window with it.
#[test]
fn guard_answers_the_window_before_the_browser_call_finishes() {
    let (release, held) = mpsc::channel::<()>();
    let held = Arc::new(Mutex::new(held));
    let (sent, released) = mpsc::channel();
    // The browser call waits for the test to let it go on, and says whether that came in time.
    ask_guard("https://carpathian.ai/synevyr", move |_, _: &Url| {
        sent.send(held.lock().unwrap().recv_timeout(WAIT).is_ok()).unwrap();
    });
    // A guard that already gave up waiting has dropped the other end, and the check below says so.
    let _ = release.send(());
    assert_eq!(released.iter().collect::<Vec<_>>(), [true]);
}

#[test]
fn guard_lets_the_console_load() {
    assert_eq!(navigate("http://localhost:5173/"), (true, Vec::new()));
}

#[test]
fn guard_sends_a_web_page_to_the_browser_instead_of_the_window() {
    let page = "https://carpathian.ai/synevyr";
    assert_eq!(navigate(page), (false, vec![page.to_owned()]));
}

#[test]
fn guard_refuses_a_file() {
    assert_eq!(navigate("file:///etc/passwd"), (false, Vec::new()));
}
