use std::ffi::OsString;
use std::sync::{Arc, Mutex};

use synevyr_testkit::not_unicode;
use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri::utils::config::{Config, WindowConfig};
use tauri::utils::{Theme, TitleBarStyle};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use super::{BACKGROUND, MAIN, build_main, is_background_launch, on_run_event};
use crate::error::AppError;

const APP_PATH: &str = "/Applications/Synevyr.app/Contents/MacOS/synevyr-app";

#[test]
fn is_background_launch_with_the_login_flag_is_true() {
    assert!(is_background_launch([APP_PATH, BACKGROUND].map(OsString::from)));
}

#[test]
fn is_background_launch_opened_by_hand_is_false() {
    assert!(!is_background_launch([APP_PATH].map(OsString::from)));
}

#[test]
fn is_background_launch_next_to_an_argument_that_is_not_unicode_still_finds_the_flag() {
    let args = [OsString::from(APP_PATH), not_unicode(), OsString::from(BACKGROUND)];
    assert!(is_background_launch(args));
}

/// The mock event loop handles one message a pass. The close is sent once the loop runs, since
/// before that the mock drops a closed window without asking. A window that's let go ends the
/// loop, as the last window closing ends the app; a kept one is destroyed to end it.
#[test]
fn on_run_event_closing_the_main_window_keeps_it() {
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build().unwrap();
    let kept = Arc::new(Mutex::new(false));
    let seen = Arc::clone(&kept);
    let mut asked = false;
    app.run_return(move |handle, event| {
        on_run_event(handle, &event);
        let Some(window) = handle.get_webview_window(MAIN) else { return };
        if let RunEvent::Ready = event {
            window.close().unwrap();
        } else if let RunEvent::WindowEvent { event: WindowEvent::CloseRequested { .. }, .. } =
            event
        {
            asked = true;
        } else if let RunEvent::MainEventsCleared = event
            && asked
        {
            *seen.lock().unwrap() = true;
            window.destroy().unwrap();
        }
    });
    assert!(*kept.lock().unwrap());
}

const TAURI_CONFIG: &str = include_str!("../../tauri.conf.json");
const CONSOLE_TOKENS: &str = include_str!("../../../../console/src/styles/tokens.css");

/// The first hex color after `key` in `text`, such as `#111827` after `"backgroundColor"`.
fn color_after<'text>(text: &'text str, key: &str) -> Option<&'text str> {
    let (_, rest) = text.split_once(key)?;
    rest.split(|letter: char| matches!(letter, '"' | ':' | ';' | ',') || letter.is_whitespace())
        .find(|part| !part.is_empty())
        .filter(|part| part.starts_with('#'))
}

/// The main window as `tauri.conf.json` declares it. Tauri reads a misspelled `theme` as light
/// and a misspelled `titleBarStyle` as visible, so the tests below read the config as it does.
fn main_window() -> WindowConfig {
    let config: Config = serde_json::from_str(TAURI_CONFIG).unwrap();
    config.app.windows.into_iter().find(|window| window.label == MAIN).unwrap()
}

/// Tauri panics inside its own setup when a window it builds won't open. Left to the app, the
/// window is a startup step, and a failure there reaches the message box instead.
#[test]
fn main_window_is_left_for_the_app_to_build() {
    assert!(!main_window().create);
}

/// Built visible, the window would open on a launch from the login item, which keeps it
/// hidden, and on every launch before the daemon it needs has started.
#[test]
fn main_window_is_built_hidden_until_shown() {
    assert!(!main_window().visible);
}

#[test]
fn build_main_builds_the_window_the_config_declares() {
    let mut context = mock_context(noop_assets());
    context.config_mut().app.windows = vec![main_window()];
    let app = mock_builder().build(context).unwrap();
    build_main(&app).unwrap();
    assert!(app.get_webview_window(MAIN).is_some());
}

#[test]
fn build_main_with_no_main_window_in_the_config_fails_naming_it() {
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let error = build_main(&app).unwrap_err();
    assert!(matches!(error, AppError::NoWindow(MAIN)), "{error}");
}

/// A light window draws its native chrome light around the dark console: the title bar on
/// Windows and macOS, and the webview's menus and scrollbars.
#[test]
fn main_window_is_dark_themed() {
    assert_eq!(main_window().theme, Some(Theme::Dark));
}

/// A transparent title bar shows the window's background, the console's ground, where macOS
/// draws its own grey bar otherwise. Windows and Linux ignore the setting.
#[test]
fn main_window_title_bar_on_macos_is_transparent() {
    assert_eq!(main_window().title_bar_style, TitleBarStyle::Transparent);
}

#[test]
fn window_background_matches_the_console_ground() {
    let window = color_after(TAURI_CONFIG, "\"backgroundColor\"");
    let ground = color_after(CONSOLE_TOKENS, "--ground:");
    assert!(ground.is_some(), "tokens.css names no --ground color");
    assert!(
        window.zip(ground).is_some_and(|(window, ground)| window.eq_ignore_ascii_case(ground)),
        "the main window's backgroundColor {window:?} is not the console's --ground {ground:?}"
    );
}
