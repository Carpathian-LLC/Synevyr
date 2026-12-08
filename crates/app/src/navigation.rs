//! The app's window shows the console and nothing else. Tauri lets a window go to any address
//! unless something refuses, so the webview's own link menu ("Open Link") would leave it on a
//! website with no way back. Every navigation goes through [`destination`] instead: a page of the
//! console loads, a web page opens in the user's browser while the window stays where it is, and
//! anything else, such as a file or a script, is refused.

#[cfg(test)]
mod tests;

use tauri::plugin::{Builder, TauriPlugin};
use tauri::utils::config::Config;
use tauri::{AppHandle, Manager, Runtime, Url};
use tauri_plugin_opener::OpenerExt;

use crate::window::MAIN;

/// The guard's plugin name, which no other plugin of the app uses and Tauri doesn't reserve.
const NAME: &str = "navigation-guard";
/// The host the Windows webview serves the bundle on, since it can't serve Tauri's scheme.
const TAURI_LOCALHOST: &str = "tauri.localhost";

/// Where the console the window shows is served from, which differs by build and by OS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Console {
    /// A development build: the dev server `build.devUrl` names, such as `http://localhost:5173`.
    DevServer(Url),
    /// A built app on macOS or Linux, where the webview serves the bundle at `tauri://localhost`.
    TauriScheme,
    /// A built app on Windows, whose webview serves the bundle at `http://tauri.localhost`.
    TauriLocalhost {
        /// Whether the main window sets `useHttpsScheme`, which moves the bundle to
        /// `https://tauri.localhost`.
        https: bool,
    },
}

impl Console {
    /// The console this build of the app shows, chosen the way Tauri chooses the window's
    /// address.
    pub fn of_this_build(config: &Config) -> Self {
        Self::of_build(config, tauri::is_dev(), cfg!(windows))
    }

    /// The console a build shows: the dev server in a development build that names one,
    /// otherwise the bundle, in the form the OS serves it in.
    fn of_build(config: &Config, is_dev: bool, is_windows: bool) -> Self {
        if is_dev && let Some(server) = &config.build.dev_url {
            return Self::DevServer(server.clone());
        }
        if !is_windows {
            return Self::TauriScheme;
        }
        let https =
            config.app.windows.iter().any(|window| window.label == MAIN && window.use_https_scheme);
        Self::TauriLocalhost { https }
    }

    /// The scheme, host and port every page of the console has. A parsed address leaves out
    /// its scheme's own port, which is the port the bundle is served on.
    fn origin(&self) -> (&str, Option<&str>, Option<u16>) {
        match self {
            Self::DevServer(server) => (server.scheme(), server.host_str(), server.port()),
            Self::TauriScheme => ("tauri", Some("localhost"), None),
            Self::TauriLocalhost { https: false } => ("http", Some(TAURI_LOCALHOST), None),
            Self::TauriLocalhost { https: true } => ("https", Some(TAURI_LOCALHOST), None),
        }
    }
}

/// Where an address the window is asked to load goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Destination {
    /// A page of the console, which the window loads.
    Window,
    /// A web page, which opens in the user's browser while the window stays on the console.
    Browser,
    /// Anything else, such as a file or a script, which nothing opens.
    Refused,
}

/// Where `address` goes. Only the console's own scheme, host and port stay in the window, so a
/// host that starts like the console's, or another port on the same machine, never does.
fn destination(address: &Url, console: &Console) -> Destination {
    if (address.scheme(), address.host_str(), address.port()) == console.origin() {
        Destination::Window
    } else if matches!(address.scheme(), "http" | "https") {
        Destination::Browser
    } else {
        Destination::Refused
    }
}

/// The plugin that keeps the app's windows on `console`. Tauri asks it before each navigation:
/// a page of the console loads, a web page opens in the user's browser instead, and anything
/// else is refused.
pub fn guard<R: Runtime>(console: Console) -> TauriPlugin<R> {
    guard_opening_with(console, |app: &AppHandle<R>, address: &Url| {
        // No window waits on this, so a failure has no one to tell. The window stays on the
        // console either way, and the link's own click reports a browser that won't open.
        let _ = open_in_browser(app, address.as_str());
    })
}

/// [`guard`], with `open` taking the web pages it turns away. `open` runs on one of Tauri's
/// blocking threads, so the guard answers without waiting on it: the webview asks on the main
/// thread and holds the navigation until the answer, Tauri keeps its plugins locked meanwhile,
/// and a browser call can wait on the shell. Tauri's `run_on_main_thread` won't do, since asked
/// from the main thread it runs the call at once.
fn guard_opening_with<R: Runtime>(
    console: Console,
    open: impl Fn(&AppHandle<R>, &Url) + Clone + Send + 'static,
) -> TauriPlugin<R> {
    Builder::new(NAME)
        .on_navigation(move |webview, address| match destination(address, &console) {
            Destination::Window => true,
            Destination::Browser => {
                let (open, app, address) =
                    (open.clone(), webview.app_handle().clone(), address.clone());
                tauri::async_runtime::spawn_blocking(move || open(&app, &address));
                false
            }
            Destination::Refused => false,
        })
        .build()
}

/// How a command opens a web page in the user's browser. The app manages the default, which
/// hands the page to the opener plugin; a test manages one that records the call instead, so no
/// test starts a browser.
pub struct Browser<R: Runtime>(
    pub fn(&AppHandle<R>, &str) -> Result<(), tauri_plugin_opener::Error>,
);

impl<R: Runtime> Default for Browser<R> {
    fn default() -> Self {
        Self(open_in_browser)
    }
}

/// Opens `address` in the user's default browser. The call waits on the system: on macOS until
/// `/usr/bin/open` returns, elsewhere while the shell starts the browser, so it never runs on
/// the main thread.
fn open_in_browser<R: Runtime>(
    app: &AppHandle<R>,
    address: &str,
) -> Result<(), tauri_plugin_opener::Error> {
    app.opener().open_url(address, None::<&str>)
}
