# Synevyr logo

The two master logo files live in `logo/` next to this page, and every logo the app ships is cut from them: the console sidebar logo, the app icons and the tray icon. Copies are used as drawn. A copy may be trimmed, scaled or padded, never recolored. The one exception is the macOS menu bar icon, which keeps the mark's shape and drops its colors because macOS draws menu bar icons in one color.

## Files

| File | What it is | Size in pixels | Art fills |
| --- | --- | --- | --- |
| [synevyr-mark.png](logo/synevyr-mark.png) | The mark: mountains, pines and a lake, with no wordmark. The source of the app and tray icons | 1536 by 1024 | (49, 144) to (1487, 880) |
| [synevyr-logo-dark.png](logo/synevyr-logo-dark.png) | The mark with the SYNEVYR wordmark to its right, in white, for a dark background. The source of the sidebar logo | 3236 by 803 | (94, 155) to (3072, 647) |

Both are on a transparent background. To replace a master, save the new file under the same name and recut every copy listed below.

## Colors

| Color | Value | Where |
| --- | --- | --- |
| Mountain blue | `#0063B5` | Mountains and pines |
| Lake blue | `#058FCB` | The water |
| White | `#FFFFFF` | The wordmark in `synevyr-logo-dark.png` |

On the sidebar ground `--sidebar-ground` (`#0C121E`), the wordmark has a contrast of 18.73:1, lake blue 5.17:1, and mountain blue 3.08:1. WCAG 2.2 exempts logos from its contrast rules, but the mountains only just clear the 3:1 it sets for meaningful graphics, so a lighter sidebar ground would put them under it. Lake blue is also the palette's Lake Blue, described in [palette.md](palette.md).

## Copies the app ships

| Copy | Cut from | How |
| --- | --- | --- |
| `console/src/assets/logo.png`, the sidebar logo | `synevyr-logo-dark.png` | Trimmed to the art and scaled to 508 by 84, three device pixels for each of the 28 CSS pixels the `--logo-height` token gives `.sidebar-logo`, so it stays sharp on 2x and 3x screens |
| `crates/app/icons/32x32.png`, `128x128.png`, `icon.png`, `icon.icns`, `icon.ico`, the app icons | `synevyr-mark.png` | Trimmed to the art and centered on a transparent 1024 by 1024 square, 896 pixels wide with 64 pixels clear on each side and no background tile, then given to `cargo tauri icon`. Only the five files `bundle.icon` in `tauri.conf.json` names are kept |
| `crates/app/icons/32x32.png`, the Windows and Linux tray icon | `synevyr-mark.png` | The 32 pixel app icon, named by `app.trayIcon.iconPath` in `tauri.conf.json` |
| `crates/app/icons/tray-template.png`, the macOS menu bar icon | `synevyr-mark.png` | The mark's silhouette in black on transparent, 70 by 44 with the art 36 pixels tall and 4 clear pixels above and below. Tauri draws one pixel per point up to the menu bar's 22 points, so the 44 pixels show at 22 points at twice the density, with the art at 18. `crates/app/src/tray.rs` sets it as a template, so macOS colors it to match the menu bar |

The tests in `crates/app/src/tray/tests.rs` check that every icon `tauri.conf.json` names exists and is square, and that the menu bar template is black with a shape. The template is compiled into the app, so a missing file fails the build. A missing sidebar logo fails the console build.

## Keywords

logo, brand, mark, wordmark, Synevyr logo, logo files, master files, synevyr-mark.png, synevyr-logo-dark.png, app icon, cargo tauri icon, icns, ico, sidebar logo, logo-height, tray icon, menu bar icon, template image, mountain blue, lake blue, transparent PNG, contrast, recolor
