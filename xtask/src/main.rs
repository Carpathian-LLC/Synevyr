//! The repository's own tooling, run as `cargo xtask <command>`.
//!
//! `check` runs every gate a change must pass. `console` writes the console bundle the desktop
//! app embeds, and `console --dev` serves the screens with hot reload for `cargo tauri dev`.
//! `python` fetches the Python runtime archive the desktop app ships. `release` builds the
//! signed macOS disk image Carpathian's store offers. `index` regenerates the indexes, and
//! `docs --check` holds the documentation to the structure its standard requires.

mod boundaries;
mod check;
mod console;
mod docs;
mod index;
mod output;
mod python;
mod release;
mod walk;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};

const USAGE: &str = "usage: cargo xtask <check | console [--dev] | python | release | \
                     index [--check] | docs --check>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            output::failure(&error);
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<()> {
    let root = repo_root()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["check"] => check::run_all(&root),
        ["console"] => console::run(&root, console::BUNDLE),
        ["console", "--dev"] => console::run(&root, console::DEV),
        ["python"] => python::fetch(&root),
        ["release"] => release::run(&root),
        ["index"] => index::write(&root),
        ["index", "--check"] => index::verify(&root),
        ["docs", "--check"] => docs::verify(&root),
        _ => bail!("{USAGE}"),
    }
}

/// The workspace root, which is the folder holding this crate.
fn repo_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("the xtask crate has no parent folder")
}
