//! `cargo xtask python`: fetches the Python runtime archive the desktop app ships, into
//! `target/python-wasi`, and holds it to the SHA-256 in `synevyr_protocol::python`. An archive
//! already there with the pinned hash is kept, so the network is needed once per checkout.
//! The download goes through curl, which macOS, Windows 10 and later, and Linux ship.

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use synevyr_protocol::python;

use crate::output;

/// One archive to fetch and the hash it must have.
pub(crate) struct Pin {
    /// Its file name.
    pub(crate) archive: &'static str,
    /// Where it's fetched from.
    pub(crate) url: &'static str,
    /// Its SHA-256, in lowercase hex.
    pub(crate) sha256: &'static str,
}

/// The CPython WASI build.
const PYTHON: Pin = Pin { archive: python::ARCHIVE, url: python::URL, sha256: python::SHA256 };

/// Fetches the Python archive into the repository at `root`, unless it's there already.
///
/// # Errors
///
/// Fails when curl can't fetch it or what came back isn't the pinned archive.
pub(crate) fn fetch(root: &Path) -> Result<()> {
    fetch_with(&root.join(python::FETCHED_IN), &PYTHON, download).map(|_| ())
}

/// The archive `pin` names in `folder`, fetched through `get` when it's missing or its hash
/// isn't the pinned one. A download is written beside the archive first and renamed only once
/// its hash matches, so a failed or altered download never takes the archive's place.
///
/// # Errors
///
/// Fails when `get` fails or what it wrote has another hash.
pub(crate) fn fetch_with(
    folder: &Path,
    pin: &Pin,
    get: impl FnOnce(&str, &Path) -> Result<()>,
) -> Result<PathBuf> {
    let archive = folder.join(pin.archive);
    if archive.is_file() && sha256_of(&archive)? == pin.sha256 {
        return Ok(archive);
    }
    fs::create_dir_all(folder).with_context(|| format!("could not make {}", folder.display()))?;
    let partial = folder.join(format!("{}.part", pin.archive));
    output::line(&format!("==> python: fetching {}", pin.url));
    let fetched = get(pin.url, &partial).and_then(|()| {
        let found = sha256_of(&partial)?;
        if found != pin.sha256 {
            bail!("{} has SHA-256 {found}, not the pinned {}", pin.url, pin.sha256);
        }
        Ok(())
    });
    if let Err(error) = fetched {
        // What came back is unusable, so it's not kept where a later run could take it.
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    fs::rename(&partial, &archive)
        .with_context(|| format!("could not move the download to {}", archive.display()))?;
    Ok(archive)
}

/// The SHA-256 of the file at `path`, in lowercase hex.
fn sha256_of(path: &Path) -> Result<String> {
    python::digest(path).with_context(|| format!("could not read {}", path.display()))
}

/// Fetches `url` to `to` with curl, over https only, failing on an HTTP error.
fn download(url: &str, to: &Path) -> Result<()> {
    let status = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error", "--proto", "=https"])
        .arg("--output")
        .arg(to)
        .arg(url)
        .status()
        .context("could not start curl. Install curl first")?;
    if !status.success() {
        bail!("curl could not fetch {url}: it exited with {status}");
    }
    Ok(())
}
