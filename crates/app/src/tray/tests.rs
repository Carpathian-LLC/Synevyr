use std::path::{Path, PathBuf};

use tauri::Context;
use tauri::test::MockRuntime;

use super::ICON;

/// The eight bytes every PNG file opens with.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

fn shipped_context() -> Context<MockRuntime> {
    tauri::generate_context!(test = true)
}

fn read_u32_be(bytes: &[u8]) -> u32 {
    u32::from_be_bytes(bytes.try_into().unwrap())
}

// A PNG's header chunk comes first, and holds its width and then its height.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert!(png.starts_with(PNG_SIGNATURE), "not a PNG");
    (read_u32_be(&png[16..20]), read_u32_be(&png[20..24]))
}

// An ICO file lists each picture in 16 bytes, width then height, where 0 stands for 256.
fn ico_sizes(ico: &[u8]) -> Vec<(u32, u32)> {
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    let side = |byte: u8| if byte == 0 { 256 } else { u32::from(byte) };
    (0..count)
        .map(|index| {
            let entry = &ico[6 + 16 * index..];
            (side(entry[0]), side(entry[1]))
        })
        .collect()
}

// An ICNS file is a run of chunks, each a type and a length. The sizes macOS draws hold PNGs; the
// rest are fixed squares.
fn icns_pngs(icns: &[u8]) -> Vec<&[u8]> {
    let mut pngs = Vec::new();
    let mut at = 8;
    while at < icns.len() {
        let length = usize::try_from(read_u32_be(&icns[at + 4..at + 8])).unwrap();
        let data = &icns[at + 8..at + length];
        if data.starts_with(PNG_SIGNATURE) {
            pngs.push(data);
        }
        at += length;
    }
    pngs
}

fn icns_png_sizes(icns: &[u8]) -> Vec<(u32, u32)> {
    icns_pngs(icns).into_iter().map(png_size).collect()
}

fn picture_sizes(icon: &Path) -> Vec<(u32, u32)> {
    let bytes = std::fs::read(icon).unwrap_or_else(|error| panic!("{}: {error}", icon.display()));
    match icon.extension().and_then(|extension| extension.to_str()) {
        Some("png") => vec![png_size(&bytes)],
        Some("ico") => ico_sizes(&bytes),
        Some("icns") => icns_png_sizes(&bytes),
        _ => panic!("no reader for {}", icon.display()),
    }
}

// The Tauri CLI packs the tray library into the Linux installers only for an icon the config
// declares, and the AppImage won't open without it.
#[test]
fn tray_config_as_shipped_declares_the_icon_place_icon_takes() {
    let context = shipped_context();

    let declared = context.config().app.tray_icon.as_ref().and_then(|tray| tray.id.as_deref());

    assert_eq!(declared, Some(ICON));
}

// Apple asks for template images in black and clear. A color mark copied over the template would
// lose its colors in the menu bar without a word, and a blank one would leave an empty slot.
#[test]
fn tray_template_as_shipped_is_black_with_a_shape() {
    let template = super::template_icon();

    let (pixels, _) = template.rgba().as_chunks::<4>();

    assert!(pixels.iter().all(|pixel| pixel[..3] == [0, 0, 0]), "a template is black");
    assert!(pixels.iter().any(|pixel| pixel[3] == u8::MAX), "a template has a shape");
}

// The Dock, the taskbar and the tray fit an icon into a square, so a missing file fails the
// bundle and an oblong one shows stretched.
#[test]
fn config_icons_as_shipped_are_square_pictures() {
    let context = shipped_context();
    let config = context.config();
    let tray = config.app.tray_icon.as_ref().map(|tray| tray.icon_path.clone());
    let icons = config.bundle.icon.iter().map(PathBuf::from).chain(tray);

    for icon in icons {
        let sizes = picture_sizes(&Path::new(env!("CARGO_MANIFEST_DIR")).join(icon));

        assert_ne!(sizes, Vec::<(u32, u32)>::new());
        assert!(sizes.iter().all(|(width, height)| width == height), "{sizes:?}");
    }
}

// macOS draws an app icon as given, so the art keeps the margin Apple's grid leaves around the
// body, 100 of every 1024 pixels on each side, or the Dock shows it larger than its neighbors.
// The sizes the Dock and Finder draw large are checked; the smallest blur the edge too much.
#[test]
fn mac_icon_as_shipped_keeps_the_margin_the_dock_expects() {
    let icns =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/icon.icns")).unwrap();
    let large = icns_pngs(&icns).into_iter().filter(|png| png_size(png).0 >= 128);
    let mut checked = 0;
    for png in large {
        let image = tauri::image::Image::from_bytes(png).unwrap();
        let side = image.width();
        let (pixels, _) = image.rgba().as_chunks::<4>();
        let alpha = |x: u32, y: u32| pixels[usize::try_from(y * side + x).unwrap()][3];
        let (margin, body) = (side * 9 / 100, side * 11 / 100);
        let edge = |at: u32| at < margin || at >= side - margin;
        let bare = (0..side).all(|y| (0..side).all(|x| !(edge(x) || edge(y)) || alpha(x, y) < 128));

        assert!(bare, "the {side}px icon draws inside its margin");
        assert!(alpha(body, side / 2) >= 128, "the {side}px icon leaves too wide a margin");
        checked += 1;
    }
    assert!(checked >= 4, "only {checked} large sizes in icon.icns");
}

// The Mac installer window shows the background art at the window's size, with the app on the
// left and the Applications folder on the right of the arrow it draws, so a missing file fails
// the bundle and a position outside the window hides an icon.
#[test]
fn installer_window_as_shipped_shows_its_art_with_the_app_left_of_applications() {
    let context = shipped_context();
    let dmg = &context.config().bundle.macos.dmg;
    let art = dmg.background.as_ref().expect("the installer window has background art");
    let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(art)).unwrap();
    let size = &dmg.window_size;
    let inside = |at: &tauri::utils::config::Position| at.x < size.width && at.y < size.height;

    assert!(bytes.starts_with(b"MM\0*") || bytes.starts_with(b"II*\0"), "not a TIFF");
    assert!(inside(&dmg.app_position), "the app sits outside the window");
    assert!(inside(&dmg.application_folder_position), "Applications sits outside the window");
    assert!(dmg.app_position.x < dmg.application_folder_position.x);
}
