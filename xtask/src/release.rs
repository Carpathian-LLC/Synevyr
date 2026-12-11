//! `cargo xtask release`: the macOS app as one disk image that runs on Apple silicon and Intel
//! Macs, signed with the Developer ID certificate `APPLE_SIGNING_IDENTITY` names, and notarized
//! when Apple's credentials are set. Signing and notarizing are the Tauri CLI's own, so this
//! checks the variables before the long build starts and says where the image landed.
//! `Documentation/agent/design/releasing.md` says what to set and where the image goes next.

#[cfg(test)]
mod tests;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use cargo_metadata::MetadataCommand;
use serde_json::Value;

use crate::check::{cargo, run_cargo};
use crate::output;

/// The variable naming the certificate to sign with. The Tauri CLI reads it in place of the
/// config's `signingIdentity`, which stays `-` (ad hoc) so no one's certificate is in the repo.
pub(crate) const IDENTITY: &str = "APPLE_SIGNING_IDENTITY";
/// What Tauri notarizes with first: an Apple ID, its app-specific password and the team.
pub(crate) const APPLE_ID: [&str; 3] = ["APPLE_ID", "APPLE_PASSWORD", "APPLE_TEAM_ID"];
/// What it notarizes with otherwise: an App Store Connect API key, its issuer and its file.
pub(crate) const API_KEY: [&str; 3] = ["APPLE_API_KEY", "APPLE_API_ISSUER", "APPLE_API_KEY_PATH"];
/// The target Tauri builds both kinds of Mac for, joining their two binaries with lipo.
const UNIVERSAL: &str = "universal-apple-darwin";
/// The targets the universal build compiles, Apple silicon and Intel. Tauri checks each only
/// as it reaches it, so a missing Intel target would fail after the whole Apple silicon build.
const MAC_TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
/// The desktop app's crate, relative to the repository root.
const APP: &str = "crates/app";
/// The app's Tauri config, relative to its crate.
const CONFIG: &str = "tauri.conf.json";
/// The app's package, whose version the config leaves to the workspace.
const APP_PACKAGE: &str = "synevyr-app";

/// How the build is notarized, chosen by which of Apple's variables are set.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Notarization {
    /// With the Apple ID in [`APPLE_ID`].
    AppleId,
    /// With the App Store Connect key in [`API_KEY`].
    ApiKey,
    /// Not at all, since neither set is.
    Skipped,
}

/// What Carpathian's upload form asks for about a build.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Release {
    /// The app's name, which starts the disk image's file name.
    pub(crate) product: String,
    /// The version people see, such as `0.1.0`.
    pub(crate) version: String,
    /// The build number, which only goes up.
    pub(crate) build: String,
}

impl Release {
    /// Where Tauri writes this release's universal disk image, in the build folder `target`.
    pub(crate) fn disk_image(&self, target: &Path) -> PathBuf {
        let name = format!("{}_{}_universal.dmg", self.product, self.version);
        target.join(UNIVERSAL).join("release/bundle/dmg").join(name)
    }
}

/// Builds the signed universal disk image of the app in the repository at `root`, notarized
/// when Apple's credentials are set, and prints where it is.
///
/// # Errors
///
/// Fails off a Mac, when `APPLE_SIGNING_IDENTITY` names no certificate, when only part of a set
/// of notarization variables is set, or when a build step fails.
pub(crate) fn run(root: &Path) -> Result<()> {
    if !cfg!(target_os = "macos") {
        bail!(
            "cargo xtask release builds the macOS app, so it runs on a Mac. Build the Windows \
             and Linux installers with cargo tauri build on those systems"
        );
    }
    let cargo = cargo("release")?;
    check_identity(env::var_os(IDENTITY))?;
    let notarization = notarization(|name| env::var_os(name).is_some())?;
    let (release, image) = read_release(root)?;
    output::line(&format!("==> release: {}", describe(&notarization)));
    add_targets(root)?;
    let build = ["tauri", "build", "--target", UNIVERSAL, "--bundles", "dmg"];
    run_cargo(&cargo, &root.join(APP), &build)?;
    if !image.is_file() {
        bail!("the build finished without writing {}", image.display());
    }
    let state = match notarization {
        Notarization::AppleId | Notarization::ApiKey => "signed and notarized",
        Notarization::Skipped => "signed, not notarized",
    };
    output::line(&format!(
        "{} {}, build {}, {state}: {}",
        release.product,
        release.version,
        release.build,
        image.display()
    ));
    Ok(())
}

/// Holds the signing identity to a certificate's name. Unset, the config's `-` would sign ad
/// hoc, which a Mac won't open from a download without a trip to System Settings.
///
/// # Errors
///
/// Fails when `identity` is missing, empty or `-`, saying where to find the name.
pub(crate) fn check_identity(identity: Option<OsString>) -> Result<()> {
    match identity {
        Some(name) if !name.is_empty() && name != "-" => Ok(()),
        _ => bail!(
            "set {IDENTITY} to the name of your Developer ID Application certificate, which \
             `security find-identity -v -p codesigning` lists"
        ),
    }
}

/// How to notarize, given `is_set` to say which variables are set. The Apple ID wins when both
/// sets are, as it does in the Tauri CLI.
///
/// # Errors
///
/// Fails when only part of a set is set, since Tauri would then skip notarizing without
/// failing, naming the variables still to set.
pub(crate) fn notarization(is_set: impl Fn(&str) -> bool) -> Result<Notarization> {
    for (names, kind) in [(APPLE_ID, Notarization::AppleId), (API_KEY, Notarization::ApiKey)] {
        let (set, missing): (Vec<&str>, Vec<&str>) = names.iter().partition(|name| is_set(name));
        if missing.is_empty() {
            return Ok(kind);
        }
        if !set.is_empty() {
            bail!(
                "to notarize, set {} too, or unset {} to build without notarizing",
                missing.join(", "),
                set.join(", ")
            );
        }
    }
    Ok(Notarization::Skipped)
}

/// What the build will do about notarizing, naming variables and never their values.
fn describe(notarization: &Notarization) -> String {
    match notarization {
        Notarization::AppleId => "notarizing with the Apple ID in APPLE_ID".to_owned(),
        Notarization::ApiKey => {
            "notarizing with the App Store Connect key in APPLE_API_KEY".to_owned()
        }
        Notarization::Skipped => format!(
            "not notarizing. Set {}, or {}, to notarize",
            APPLE_ID.join(", "),
            API_KEY.join(", ")
        ),
    }
}

/// The release the app at `root` builds, and where its disk image will land.
fn read_release(root: &Path) -> Result<(Release, PathBuf)> {
    let (product, build) = read_config(&root.join(APP).join(CONFIG))?;
    let metadata = MetadataCommand::new()
        .current_dir(root)
        .no_deps()
        .exec()
        .context("could not read the workspace with cargo metadata")?;
    let version = metadata
        .packages
        .iter()
        .find(|package| package.name.as_str() == APP_PACKAGE)
        .map(|package| package.version.to_string())
        .with_context(|| format!("the workspace has no {APP_PACKAGE} package"))?;
    let release = Release { product, version, build };
    let image = release.disk_image(metadata.target_directory.as_std_path());
    Ok((release, image))
}

/// The product name and build number in the Tauri config at `path`.
///
/// # Errors
///
/// Fails when the file can't be read or parsed, or lacks either one.
pub(crate) fn read_config(path: &Path) -> Result<(String, String)> {
    let shown = path.display();
    let text = fs::read_to_string(path).with_context(|| format!("could not read {shown}"))?;
    let config: Value =
        serde_json::from_str(&text).with_context(|| format!("could not parse {shown}"))?;
    let field = |pointer: &str| {
        config
            .pointer(pointer)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .with_context(|| format!("{shown} has no {pointer}"))
    };
    Ok((field("/productName")?, field("/bundle/macOS/bundleVersion")?))
}

/// Adds the standard library for both kinds of Mac to the toolchain the repository pins.
fn add_targets(root: &Path) -> Result<()> {
    let status = Command::new("rustup")
        .args(["target", "add"])
        .args(MAC_TARGETS)
        .current_dir(root)
        .status()
        .context("could not start rustup. Install Rust with rustup first")?;
    if !status.success() {
        bail!("rustup target add exited with {status}");
    }
    Ok(())
}
