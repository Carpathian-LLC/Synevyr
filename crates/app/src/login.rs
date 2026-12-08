//! Open at login: the launcher the system starts Synevyr with when this user signs in. It's a
//! launch agent on macOS, a Run registry value on Windows and an autostart file on Linux.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use tauri::{App, Runtime};

use crate::error::LoginError;
use crate::window::BACKGROUND;

/// What the app asks of its login item. The app's own is [`AutoLaunch`].
pub trait LoginItem {
    /// Whether the system starts Synevyr when this user signs in. Ask this, not
    /// [`AutoLaunch::is_enabled`], which misses an item a Linux desktop turned off.
    ///
    /// # Errors
    ///
    /// Fails when the system's login items can't be read.
    fn is_on(&self) -> Result<bool, auto_launch::Error>;

    /// Has the system start this copy of Synevyr when this user signs in.
    ///
    /// # Errors
    ///
    /// Fails when the system's login items can't be changed.
    fn enable(&self) -> Result<(), auto_launch::Error>;

    /// The app the item starts: this copy's path.
    fn path(&self) -> &str;
}

impl LoginItem for AutoLaunch {
    fn is_on(&self) -> Result<bool, auto_launch::Error> {
        if !self.is_enabled()? {
            return Ok(false);
        }
        // On Linux the crate only checks that the autostart file exists, but a desktop's own
        // startup settings can turn it off inside the file.
        if cfg!(target_os = "linux") {
            let file = autostart_file(self.get_app_name())?;
            return Ok(autostart_entry_on(&std::fs::read_to_string(file)?));
        }
        Ok(true)
    }

    fn enable(&self) -> Result<(), auto_launch::Error> {
        AutoLaunch::enable(self)
    }

    fn path(&self) -> &str {
        self.get_app_path()
    }
}

/// Points a login item that's on at this copy of the app. The item keeps the path from when it
/// was turned on, so without this it starts nothing once the app moves or an update renames it.
///
/// # Errors
///
/// Fails when the system's login items can't be read or changed.
pub fn follow_this_copy(item: &impl LoginItem) -> Result<(), auto_launch::Error> {
    if !is_temporary(Path::new(item.path())) && item.is_on()? {
        item.enable()?;
    }
    Ok(())
}

/// Has the system start this copy of Synevyr when this user signs in.
///
/// # Errors
///
/// Fails with [`LoginError::TemporaryCopy`] when this copy runs from a place macOS removes, and
/// when the system's login items can't be changed.
pub fn turn_on(item: &impl LoginItem) -> Result<(), LoginError> {
    if is_temporary(Path::new(item.path())) {
        return Err(LoginError::TemporaryCopy);
    }
    Ok(item.enable()?)
}

// Whether the app runs from a copy macOS removes: one opened straight from its disk image, or
// one App Translocation moved to a random folder because the user opened it where it was
// downloaded. A login item pointed at either starts nothing at the next sign-in.
fn is_temporary(path: &Path) -> bool {
    path.starts_with("/Volumes")
        || path.components().any(|part| part.as_os_str() == "AppTranslocation")
}

/// The login launcher the app keeps for its window's commands, or why the system couldn't
/// build one. Without one the app opens all the same and Settings shows Open at login as
/// unavailable, with the reason.
pub struct Launcher(Result<AutoLaunch, LoginError>);

impl Launcher {
    /// The launcher, when the system could build one.
    ///
    /// # Errors
    ///
    /// Fails with why the system couldn't, which says how to add Synevyr to the login items
    /// in the system's settings instead.
    pub fn available(&self) -> Result<&AutoLaunch, &LoginError> {
        self.0.as_ref()
    }
}

impl From<Result<AutoLaunch, auto_launch::Error>> for Launcher {
    fn from(built: Result<AutoLaunch, auto_launch::Error>) -> Self {
        Self(built.map_err(LoginError::System))
    }
}

/// Builds the login launcher for the copy of the app that's running.
///
/// # Errors
///
/// Fails when the system can't say where the running app is.
pub fn launcher<R: Runtime>(app: &App<R>) -> Result<AutoLaunch, auto_launch::Error> {
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "linux")]
    let exe = {
        let env = tauri::Manager::env(app);
        launch_path(exe, env.appimage, env.appdir)
    };
    describe_launcher(&app.package_info().name, &exe.to_string_lossy()).build()
}

// What the login item starts on Linux. An AppImage unpacks itself to a new folder on every
// launch, so the launcher starts the AppImage file instead. A program started from another
// AppImage inherits that AppImage's variables, so they count only when the app runs from
// inside the folder they name.
#[cfg_attr(
    not(any(target_os = "linux", test)),
    expect(dead_code, reason = "only Linux runs apps from an AppImage")
)]
fn launch_path(exe: PathBuf, appimage: Option<OsString>, appdir: Option<OsString>) -> PathBuf {
    match (appimage, appdir) {
        (Some(appimage), Some(appdir)) if exe.starts_with(&appdir) => PathBuf::from(appimage),
        _ => exe,
    }
}

// The Linux autostart file, where the `auto-launch` crate writes it: `~/.config/autostart`, as
// its source has it, without asking `XDG_CONFIG_HOME`.
fn autostart_file(name: &str) -> Result<PathBuf, std::io::Error> {
    let home = std::env::home_dir()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no home folder"))?;
    Ok(home.join(".config").join("autostart").join(format!("{name}.desktop")))
}

// Whether an autostart file still starts the app. The XDG autostart spec skips an entry marked
// `Hidden`, and GNOME's session skips one its Startup Applications switched off.
fn autostart_entry_on(entry: &str) -> bool {
    !entry.lines().filter_map(|line| line.split_once('=')).any(|(key, value)| {
        matches!(
            (key.trim(), value.trim()),
            ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false")
        )
    })
}

/// The launcher for the app at `path`: it starts the app in the background, for this user only.
fn describe_launcher(name: &str, path: &str) -> AutoLaunchBuilder {
    let mut builder = AutoLaunchBuilder::new();
    // The default tries every user's Run key first, so a copy run as administrator would
    // start Synevyr for everyone who signs in to the PC.
    builder
        .set_app_name(name)
        .set_app_path(path)
        .set_args(&[BACKGROUND])
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser);
    builder
}
