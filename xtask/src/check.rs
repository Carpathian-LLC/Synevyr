//! `cargo xtask check`: every gate a change must pass, in the order
//! `Documentation/agent/standards/testing.md` section 5 lists them, stopping at the first failure.

#[cfg(test)]
mod tests;

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::{boundaries, console, docs, index, output, python};

/// One gate, run as a cargo subcommand or inside this process.
pub(crate) enum Gate {
    /// The arguments passed to cargo.
    Cargo(&'static [&'static str]),
    /// A check this runner carries out itself.
    InProcess(fn(&Path) -> Result<()>),
}

/// The gates, in order.
pub(crate) const GATES: &[(&str, Gate)] = &[
    // Before anything compiles the desktop app, which ships the archive as a resource, and
    // before the tests, which run code on it.
    ("python", Gate::InProcess(python::fetch)),
    // Before the app compiles too, since it embeds the console's bundle.
    ("console", Gate::InProcess(console::verify)),
    ("format", Gate::Cargo(&["fmt", "--all", "--check"])),
    ("lints", Gate::Cargo(&["clippy", "--workspace", "--all-targets", "--", "--deny", "warnings"])),
    ("tests", Gate::Cargo(&["test", "--workspace", "--quiet"])),
    ("indexes", Gate::InProcess(index::verify)),
    ("docs", Gate::InProcess(docs::verify)),
    ("crate boundaries", Gate::InProcess(boundaries::verify)),
    ("dependencies", Gate::Cargo(&["deny", "--log-level", "error", "check"])),
];

/// Runs every gate against the repository at `root`.
///
/// # Errors
///
/// Fails naming the first gate that fails. The gates after it don't run.
pub(crate) fn run_all(root: &Path) -> Result<()> {
    let cargo = cargo("check")?;
    run_gates(GATES, |label, gate| {
        output::line(&format!("==> {label}"));
        match gate {
            Gate::Cargo(args) => run_cargo(&cargo, root, args),
            Gate::InProcess(check) => check(root),
        }
    })?;
    output::line("All checks passed.");
    Ok(())
}

/// Runs each gate through `run` in order, stopping at the first failure.
///
/// # Errors
///
/// Returns the first gate's error, naming the gate.
pub(crate) fn run_gates<G>(
    gates: &[(&str, G)],
    mut run: impl FnMut(&str, &G) -> Result<()>,
) -> Result<()> {
    for (label, gate) in gates {
        run(label, gate).with_context(|| format!("the {label} check failed"))?;
    }
    Ok(())
}

/// The cargo running this command, which `cargo xtask <command>` names in `CARGO`.
///
/// # Errors
///
/// Fails when `CARGO` isn't set, because the runner was started some other way.
pub(crate) fn cargo(command: &str) -> Result<OsString> {
    std::env::var_os("CARGO").with_context(|| {
        format!("CARGO is not set. Run this as `cargo xtask {command}`, which sets it")
    })
}

/// Runs `cargo` with `args` in the folder `root`.
///
/// # Errors
///
/// Fails when cargo can't start or exits with a failure.
pub(crate) fn run_cargo(cargo: &OsStr, root: &Path, args: &[&str]) -> Result<()> {
    let shown = args.join(" ");
    let status = Command::new(cargo)
        .args(args)
        .current_dir(root)
        .status()
        .with_context(|| format!("could not start cargo {shown}"))?;
    if !status.success() {
        bail!("cargo {shown} exited with {status}");
    }
    Ok(())
}
