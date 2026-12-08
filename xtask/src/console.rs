//! The console: its checks, and the bundle the desktop app embeds when it compiles. Every step
//! is an npm script in `console/package.json`, so the commands live in one place.

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::output;

/// The console's folder, relative to the repository root.
pub(crate) const FOLDER: &str = "console";
/// The checks `cargo xtask check` runs, in order: format, lint, types, tests.
pub(crate) const CHECKS: &[&str] = &["format:check", "lint", "typecheck", "test"];
/// The script that writes `console/dist`, which the app crate embeds.
pub(crate) const BUNDLE: &str = "build";
/// The script that serves the screens with hot reload, which `cargo tauri dev` loads.
pub(crate) const DEV: &str = "dev";

/// Installs the console's packages when they are missing or older than the lockfile, then
/// runs `script`: [`BUNDLE`] to write the bundle, or [`DEV`] to serve the screens until stopped.
///
/// # Errors
///
/// Fails when npm can't be started or a step fails.
pub(crate) fn run(root: &Path, script: &str) -> Result<()> {
    install(root)?;
    npm(root, &["run", script])
}

/// Runs every console check, then writes the bundle the app's compile needs.
///
/// # Errors
///
/// Fails naming the first step that fails.
pub(crate) fn verify(root: &Path) -> Result<()> {
    install(root)?;
    for script in CHECKS {
        npm(root, &["run", script])?;
    }
    npm(root, &["run", BUNDLE])
}

/// The lockfile that names every package the console installs, relative to the console folder.
pub(crate) const LOCKFILE: &str = "package-lock.json";
/// npm's record of what it last installed, written when an install finishes.
pub(crate) const INSTALLED: &str = "node_modules/.package-lock.json";

/// Installs exactly the locked packages when what's installed may not match the lockfile.
fn install(root: &Path) -> Result<()> {
    if !needs_install(&root.join(FOLDER)) {
        return Ok(());
    }
    output::line("==> console: installing packages");
    npm(root, &["ci", "--no-audit", "--no-fund"])
}

/// Whether the console folder at `console` needs its packages installed: nothing is installed,
/// or the lockfile changed after the last install, so a package it dropped could still pass.
pub(crate) fn needs_install(console: &Path) -> bool {
    let modified = |name: &str| fs::metadata(console.join(name)).and_then(|m| m.modified()).ok();
    match (modified(INSTALLED), modified(LOCKFILE)) {
        (Some(installed), Some(locked)) => locked > installed,
        _ => true,
    }
}

fn npm(root: &Path, args: &[&str]) -> Result<()> {
    let shown = args.join(" ");
    let started = Command::new(program()).args(args).current_dir(root.join(FOLDER)).status();
    let status =
        started.with_context(|| format!("could not start npm {shown}. Install Node.js first"))?;
    if !status.success() {
        bail!("npm {shown} exited with {status}");
    }
    Ok(())
}

/// npm's launcher, which Windows names with its script extension.
#[must_use]
pub(crate) fn program() -> &'static str {
    if cfg!(windows) { "npm.cmd" } else { "npm" }
}
