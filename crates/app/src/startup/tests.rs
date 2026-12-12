use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri::utils::config::Config;

use super::started;
use crate::tray;

const TAURI_CONFIG: &str = include_str!("../../tauri.conf.json");

/// The daemon can't start on Linux without the system's CA certificates, so the deb and rpm
/// packages pull them in as they install.
#[test]
fn linux_packages_depend_on_the_ca_certificates_the_daemon_starts_with() {
    let config: Config = serde_json::from_str(TAURI_CONFIG).unwrap();
    let linux = config.bundle.linux;
    for (package, depends) in [("deb", linux.deb.depends), ("rpm", linux.rpm.depends)] {
        let depends = depends.unwrap_or_default();
        assert!(depends.iter().any(|name| name == "ca-certificates"), "{package}: {depends:?}");
    }
}

/// A mock app's config declares no tray icon, so placing the icon is a startup step that
/// fails the way a broken install would.
#[test]
fn started_with_a_step_that_fails_shows_its_error_and_answers_false() {
    let mut app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let mut shown = None;
    let ok = started(&mut app, |app| tray::place_icon(app), |text| shown = Some(text.to_owned()));
    let expected = "This copy of Synevyr is incomplete: its tauri.conf.json declares no tray icon \
                    with the id `synevyr`. Install Synevyr again, then open it.";
    assert_eq!((ok, shown.as_deref()), (false, Some(expected)));
}

/// On macOS the steps run inside the system's launch event, so a panic that got out would end
/// the app with no message, as one copy did on 2026-12-11.
#[test]
fn started_with_a_step_that_panics_shows_what_it_said_and_answers_false() {
    let mut app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let mut shown = None;
    let ok = started(&mut app, |_| panic!("the store broke"), |text| shown = Some(text.to_owned()));
    let expected = "Synevyr hit a bug while it was starting (the store broke). Open it again. If \
                    it stops again, send this message to Carpathian.";
    assert_eq!((ok, shown.as_deref()), (false, Some(expected)));
}

#[test]
fn started_with_a_step_that_panics_with_no_text_still_shows_a_message() {
    let mut app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let mut shown = None;
    let ok =
        started(&mut app, |_| std::panic::panic_any(7_u8), |text| shown = Some(text.to_owned()));
    assert!(!ok);
    assert!(shown.unwrap().contains("(it gave no details)"));
}

#[test]
fn started_with_steps_that_succeed_shows_nothing_and_answers_true() {
    let mut app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let mut shown = None;
    let ok = started(&mut app, |_| Ok(()), |text| shown = Some(text.to_owned()));
    assert_eq!((ok, shown), (true, None));
}
