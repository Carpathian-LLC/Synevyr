# Releasing Synevyr

A release is one installer per platform, uploaded by hand to Synevyr's page in Carpathian's store, carpathian.ai/apps/synevyr. On a Mac, `cargo xtask release` builds the macOS one: a universal disk image (one `.dmg` that runs on Apple silicon and Intel Macs) signed with a Developer ID certificate and notarized by Apple, so it opens on macOS 11 or later without a warning. Windows and Linux installers are built with `cargo tauri build` on those systems, because Tauri bundles only for the system it runs on.

## What you need once

- A **Developer ID Application** certificate in your login keychain. `security find-identity -v -p codesigning` lists it.
- Xcode or its command line tools, for `codesign`, `notarytool`, `lipo` and `hdiutil`.
- Rust through rustup, Node.js for the console bundle, and the Tauri CLI: `cargo install tauri-cli --version 2.13.0 --locked`.

The command adds the two Mac targets, `aarch64-apple-darwin` and `x86_64-apple-darwin`, to the pinned toolchain itself.

## Environment variables

Every value comes from your shell for the one command. None goes in a file in the repository, so nobody's certificate or Apple account is in it, and anyone can still build with `cargo tauri build`, which signs ad hoc (`signingIdentity: "-"` in `crates/app/tauri.conf.json`).

| Variable | When | Holds |
| --- | --- | --- |
| `APPLE_SIGNING_IDENTITY` | Always | The certificate's full name as `security find-identity` prints it, such as `Developer ID Application: Example, LLC (ABCDE12345)`. The Tauri CLI reads it in place of the config's `-` |
| `APPLE_ID` | Notarizing with an Apple ID | The Apple ID of a member of the team that owns the certificate |
| `APPLE_PASSWORD` | With `APPLE_ID` | An app-specific password made for it at account.apple.com, not the account's password |
| `APPLE_TEAM_ID` | With `APPLE_ID` | The team's 10-character ID, the part in parentheses in the certificate's name |
| `APPLE_API_KEY` | Notarizing with an App Store Connect key instead | The key's ID |
| `APPLE_API_ISSUER` | With `APPLE_API_KEY` | The issuer ID App Store Connect shows above its keys |
| `APPLE_API_KEY_PATH` | With `APPLE_API_KEY` | The path to the key's `.p8` file |

Set one whole set of notarization variables, or neither. With part of a set, the command stops before building and names what's missing, because the Tauri CLI would build an image that isn't notarized and only warn. With both sets, the Apple ID is used, as the Tauri CLI does. With neither, you get a signed image that isn't notarized: fine for checking a build, but don't upload it, since macOS blocks a downloaded app Apple hasn't notarized.

Keep the password out of your shell history by storing it in your keychain once (`-w` last makes `security` ask for it), then reading it back for the build:

```sh
security add-generic-password -s synevyr-notarize -a you@example.com -w
export APPLE_SIGNING_IDENTITY="Developer ID Application: Example, LLC (ABCDE12345)"
export APPLE_ID="you@example.com"
export APPLE_TEAM_ID="ABCDE12345"
export APPLE_PASSWORD="$(security find-generic-password -s synevyr-notarize -w)"
```

The command names the variables it reads and never prints a value. Don't add `--verbose` to a Tauri build while they're set: at that level the Tauri CLI logs the notarization command with the password in it.

## Build the macOS release

From the repository root:

```sh
cargo xtask release
```

In order, it:

1. Checks the variables, stopping before the build when `APPLE_SIGNING_IDENTITY` is missing, empty or `-`, or a notarization set is half set.
2. Adds the two Mac targets with rustup. The Tauri CLI checks each target only when it reaches it, so a missing Intel target would otherwise fail after the whole Apple silicon build.
3. Runs `cargo tauri build --target universal-apple-darwin --bundles dmg` in `crates/app`. Tauri compiles the app once per kind of Mac, joins the two binaries with `lipo`, signs the app with the hardened runtime and `crates/app/Entitlements.plist`, sends it to Apple's notary service, staples the ticket to it, then puts it in a disk image and signs that too. The image opens a 660 by 400 window drawn by `crates/app/dmg/background.tiff`, which reads "Install Synevyr" and "Drag to Applications" above an arrow from the app to the Applications folder. `bundle.macOS.dmg` in `tauri.conf.json` places both icons on that arrow, so move them together if the art changes. The TIFF holds a normal and a Retina copy, joined with `tiffutil -cathidpicheck`. `installer_window_as_shipped_shows_its_art_with_the_app_left_of_applications` in `crates/app/src/tray/tests.rs` fails when the art is missing or an icon sits outside the window. The app icon in `crates/app/icons/icon.icns` follows Apple's grid: the rounded body is 824 of every 1024 pixels, centered, with the rest transparent, so the Dock shows it the size of its neighbors. Every size in it, and `icon.png` and `128x128.png`, is scaled from the 1024-pixel copy; `mac_icon_as_shipped_keeps_the_margin_the_dock_expects` checks the sizes of 128 pixels and up. Redraw the art inside that margin and rebuild the file with `iconutil -c icns`.
4. Prints the version, the build number, whether it's notarized, and where the image is: `target/universal-apple-darwin/release/bundle/dmg/Synevyr_<version>_universal.dmg`.

Notarizing waits for Apple's answer, which can take a while. Two dialogs can stop the build until you answer them. The first time the certificate signs, macOS asks whether `codesign` may use its key: select **Always Allow**, or it asks again for every file. Laying out the disk image's window runs a script that controls Finder, so macOS may ask whether your terminal may control Finder: allow it, or the disk image step fails.

Tauri removes the app it built once the disk image holds it, so check the app inside the image. Set `DMG` to the path the command printed, then:

```sh
codesign --verify --strict --verbose=2 "$DMG"
hdiutil attach -readonly -nobrowse -mountpoint /tmp/synevyr-dmg "$DMG"
APP=/tmp/synevyr-dmg/Synevyr.app
codesign --verify --deep --strict --verbose=2 "$APP"
lipo -archs "$APP/Contents/MacOS/synevyr-app"
spctl --assess --type execute --verbose "$APP"
hdiutil detach /tmp/synevyr-dmg
```

Both `codesign` checks end with `satisfies its Designated Requirement`, `lipo` prints `x86_64 arm64`, and `spctl` says `accepted` with `source=Notarized Developer ID` for a notarized build. A build that isn't notarized reads `rejected` with `source=Unnotarized Developer ID`.

## What the build carries

- **One binary for both kinds of Mac.** Only the app's own binary is joined with `lipo`. The app ships no sidecar programs (`bundle.externalBin` is unset), and its one resource, the Python runtime archive, is WebAssembly, the same file on every machine. A sidecar added later has to be universal too, named `<name>-universal-apple-darwin`, or the universal build fails.
- **The hardened runtime and one entitlement.** Notarization requires the hardened runtime, which Tauri turns on by default. Under it, macOS won't let a program make memory it wrote executable, and the daemon inside the app compiles the Python runtime to machine code with wasmtime. Wasmtime makes that code executable with `mprotect` and never asks for `MAP_JIT` memory, so `com.apple.security.cs.allow-jit` wouldn't cover it. `Entitlements.plist` grants `com.apple.security.cs.allow-unsigned-executable-memory` instead, and nothing else. Signed with the hardened runtime and no entitlements, the sandbox's test that runs Python is killed by macOS before it prints anything; signed with `Entitlements.plist`, it passes.
- **macOS 11 or later.** `bundle.macOS.minimumSystemVersion` is `11.0`, the first macOS that runs on Apple silicon, so both halves of the universal app share one floor. It's also above macOS 10.14, which `rustls-platform-verifier` needs to check providers' certificates. The Tauri CLI compiles against it and writes it into the app's `Info.plist`, so an older Mac refuses to open the app instead of crashing.

## Raise the version and build number

The **version** is what people see, such as `0.1.0`. It lives in one place: `version` under `[workspace.package]` in the root `Cargo.toml`. `tauri.conf.json` has none, so the Tauri CLI reads it from `crates/app/Cargo.toml`, which inherits it, and the app reads it at compile time. A test in `xtask/src/release/tests.rs` fails if the config gains one. Raise the last number for fixes, the middle one for new features, and the first for changes that break what people rely on, then commit `Cargo.lock` with it.

The **build number** counts uploads. It's `bundle.macOS.bundleVersion` in `crates/app/tauri.conf.json`, a whole number that macOS stores as the app's `CFBundleVersion`, beside the version. Carpathian's store takes a build number that only goes up, so raise it by one for every build you upload, a rebuild of the same version included, and never lower it or start it over when the version changes. Give a Windows or Linux build of the same commit the same number.

## Upload to Carpathian's store

1. Sign in to carpathian.ai with an admin account and open **Admin** > **Shop admin** > **Apps**.
2. Open the app with the slug `synevyr`, and turn **Live** on so carpathian.ai/apps/synevyr shows it.
3. Add one release per platform, each with its installer file, the version and the build number exactly as the build printed them.

| Platform | File | Built on |
| --- | --- | --- |
| macOS | `Synevyr_<version>_universal.dmg` | A Mac, with `cargo xtask release` |
| Windows | The `-setup.exe` in `target/release/bundle/nsis` | Windows, with `cargo tauri build` |
| Linux | The `.AppImage` in `target/release/bundle/appimage` | Linux, with `cargo tauri build` |

On Linux the AppImage is the one file that runs on any distribution, which is why it's the upload. The `.deb` and `.rpm` fit only their own families. On Windows the setup program installs for the signed-in person without asking for an administrator. Only the Mac image covers both processors. The Windows and Linux files run on the processor of the machine that built them: Windows 11 on ARM runs an Intel build through its emulation, but an ARM Linux machine can't run an Intel AppImage.

## Windows and Linux

Each system builds its own installers: a Mac can't build them, and `cargo xtask release` stops with that message anywhere but a Mac. On Windows or Linux, check out the same commit and run `cargo tauri build` in `crates/app`. Those installers aren't signed with a certificate yet, so Windows warns the first time someone opens one, and nothing builds them automatically yet.

## Keywords

release, releasing, cargo xtask release, store, Carpathian store, carpathian.ai/apps/synevyr, Shop admin, Apps, slug, Live, upload, build number, bundleVersion, CFBundleVersion, version, workspace.package, Cargo.toml, universal, universal-apple-darwin, lipo, dmg, disk image, Developer ID, Developer ID Application, APPLE_SIGNING_IDENTITY, signingIdentity, ad hoc, codesign, notarization, notarize, notarytool, staple, APPLE_ID, APPLE_PASSWORD, APPLE_TEAM_ID, APPLE_API_KEY, APPLE_API_ISSUER, APPLE_API_KEY_PATH, app-specific password, App Store Connect, keychain, Always Allow, Finder, hardened runtime, Entitlements.plist, allow-unsigned-executable-memory, allow-jit, MAP_JIT, wasmtime, minimumSystemVersion, macOS 11, LSMinimumSystemVersion, sidecar, externalBin, spctl, Gatekeeper, hdiutil, check the image, installer window, dmg background, background.tiff, tiffutil, appPosition, applicationFolderPosition, Windows installer, Linux installer, AppImage, NSIS, setup.exe
