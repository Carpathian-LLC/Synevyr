use std::cell::Cell;
use std::path::PathBuf;

use auto_launch::WindowsEnableMode;

use super::{
    LoginItem, autostart_entry_on, describe_launcher, follow_this_copy, launch_path, turn_on,
};
use crate::error::LoginError;
use crate::window::BACKGROUND;

/// A login item for the app at `path` that counts how often the app turned it on.
struct FakeItem {
    on: bool,
    path: &'static str,
    enables: Cell<u32>,
}

impl FakeItem {
    fn new(on: bool) -> Self {
        Self::at(on, APP_PATH)
    }

    fn at(on: bool, path: &'static str) -> Self {
        Self { on, path, enables: Cell::new(0) }
    }
}

impl LoginItem for FakeItem {
    fn is_on(&self) -> Result<bool, auto_launch::Error> {
        Ok(self.on)
    }

    fn enable(&self) -> Result<(), auto_launch::Error> {
        self.enables.set(self.enables.get() + 1);
        Ok(())
    }

    fn path(&self) -> &str {
        self.path
    }
}

#[test]
fn follow_this_copy_when_on_points_the_item_at_this_copy() {
    let item = FakeItem::new(true);

    follow_this_copy(&item).unwrap();

    assert_eq!(item.enables.get(), 1);
}

#[test]
fn follow_this_copy_when_off_leaves_it_off() {
    let item = FakeItem::new(false);

    follow_this_copy(&item).unwrap();

    assert_eq!(item.enables.get(), 0);
}

#[test]
fn follow_this_copy_opened_from_its_disk_image_leaves_the_item_alone() {
    let item = FakeItem::at(true, DISK_IMAGE);

    follow_this_copy(&item).unwrap();

    assert_eq!(item.enables.get(), 0);
}

#[test]
fn follow_this_copy_moved_by_app_translocation_leaves_the_item_alone() {
    let item = FakeItem::at(true, TRANSLOCATED);

    follow_this_copy(&item).unwrap();

    assert_eq!(item.enables.get(), 0);
}

#[test]
fn turn_on_from_an_installed_copy_points_the_item_at_it() {
    let item = FakeItem::new(false);

    turn_on(&item).unwrap();

    assert_eq!(item.enables.get(), 1);
}

#[test]
fn turn_on_opened_from_its_disk_image_refuses_and_leaves_the_item_alone() {
    let item = FakeItem::at(false, DISK_IMAGE);

    let result = turn_on(&item);

    assert!(matches!(result, Err(LoginError::TemporaryCopy)), "{result:?}");
    assert_eq!(item.enables.get(), 0);
}

#[test]
fn turn_on_moved_by_app_translocation_refuses_and_leaves_the_item_alone() {
    let item = FakeItem::at(false, TRANSLOCATED);

    let result = turn_on(&item);

    assert!(matches!(result, Err(LoginError::TemporaryCopy)), "{result:?}");
    assert_eq!(item.enables.get(), 0);
}

const APP_PATH: &str = "/Applications/Synevyr.app/Contents/MacOS/synevyr-app";
// The disk image is gone once the user ejects it.
const DISK_IMAGE: &str = "/Volumes/Synevyr/Synevyr.app/Contents/MacOS/synevyr-app";
// macOS runs a downloaded app the user hasn't moved from a random folder it removes afterward.
const TRANSLOCATED: &str =
    "/private/var/folders/x1/T/AppTranslocation/0C7E-41A2/d/Synevyr.app/Contents/MacOS/synevyr-app";
// Where the `.deb` and `.rpm` put the app.
const INSTALLED: &str = "/usr/bin/synevyr-app";
// The AppImage file the user downloaded, and the folder it mounts itself at while it runs.
const APPIMAGE: &str = "/home/ana/Apps/Synevyr.AppImage";
const MOUNT: &str = "/tmp/.mount_SynevyX1";

#[test]
fn launch_path_running_from_its_appimage_starts_the_appimage() {
    let exe = PathBuf::from(MOUNT).join("usr/bin/synevyr-app");

    let path = launch_path(exe, Some(APPIMAGE.into()), Some(MOUNT.into()));

    assert_eq!(path, PathBuf::from(APPIMAGE));
}

// A terminal or launcher packaged as an AppImage passes its own AppImage variables to every
// program it starts.
#[test]
fn launch_path_started_from_another_appimage_starts_the_installed_app() {
    let other = Some("/home/ana/Apps/Terminal.AppImage".into());

    let path = launch_path(PathBuf::from(INSTALLED), other, Some("/tmp/.mount_TermnlY2".into()));

    assert_eq!(path, PathBuf::from(INSTALLED));
}

#[test]
fn launch_path_outside_any_appimage_starts_the_installed_app() {
    assert_eq!(launch_path(PathBuf::from(INSTALLED), None, None), PathBuf::from(INSTALLED));
}

// The autostart file the app writes on Linux, as the `auto-launch` crate lays it out.
const AUTOSTART: &str = "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Synevyr\n\
                         Comment=Synevyr startup script\nExec=/usr/bin/synevyr-app --background\n\
                         StartupNotify=false\nTerminal=false";

#[test]
fn autostart_entry_on_as_the_app_wrote_it_starts_at_login() {
    assert!(autostart_entry_on(AUTOSTART));
}

// Xfce's Session and Startup settings turn an entry off this way.
#[test]
fn autostart_entry_on_hidden_by_the_desktop_stays_off() {
    assert!(!autostart_entry_on(&format!("{AUTOSTART}\nHidden=true")));
}

// The Startup Applications tool of GNOME and Cinnamon turns an entry off this way.
#[test]
fn autostart_entry_on_switched_off_in_startup_applications_stays_off() {
    assert!(!autostart_entry_on(&format!("{AUTOSTART}\nX-GNOME-Autostart-enabled=false")));
}

#[test]
fn describe_launcher_on_any_system_registers_for_this_user_only() {
    let launcher = describe_launcher("Synevyr", APP_PATH);

    assert_eq!(launcher.windows_enable_mode, WindowsEnableMode::CurrentUser);
}

#[test]
fn describe_launcher_starts_the_app_in_the_background() {
    let launcher = describe_launcher("Synevyr", APP_PATH);

    assert_eq!(launcher.app_path.as_deref(), Some(APP_PATH));
    assert_eq!(launcher.args, Some(vec![BACKGROUND.to_owned()]));
}
