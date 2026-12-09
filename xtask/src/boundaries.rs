//! The crate dependency rules in `Documentation/agent/standards/repository-layout.md`
//! section 3, checked against the workspace manifests.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result, bail};
use cargo_metadata::{DependencyKind, MetadataCommand};

/// Which workspace crates a crate may depend on outside its dev-dependencies.
pub(crate) enum Allowed {
    /// Any workspace crate. Only the test fixtures crate, which no crate ships.
    Any,
    /// Exactly these crates.
    Only(&'static [&'static str]),
}

/// The rules, one row per crate. A crate missing from this table breaks the check, so a new
/// crate's place in the layout is decided when it's added.
pub(crate) const RULES: &[(&str, Allowed)] = &[
    ("synevyr-protocol", Allowed::Only(&[])),
    ("synevyr-client", Allowed::Only(&["synevyr-protocol"])),
    (
        "synevyr-daemon",
        Allowed::Only(&["synevyr-protocol", "synevyr-plugin-sdk", "synevyr-sandbox"]),
    ),
    (
        "synevyr-plugin-host",
        Allowed::Only(&["synevyr-protocol", "synevyr-plugin-sdk", "synevyr-sandbox"]),
    ),
    ("synevyr-sandbox", Allowed::Only(&["synevyr-protocol"])),
    ("synevyr-plugin-sdk", Allowed::Only(&["synevyr-protocol"])),
    ("synevyr-cli", Allowed::Only(&["synevyr-protocol", "synevyr-client", "synevyr-daemon"])),
    ("synevyr-app", Allowed::Only(&["synevyr-protocol", "synevyr-client", "synevyr-daemon"])),
    ("synevyr-agent", Allowed::Only(&["synevyr-protocol", "synevyr-client"])),
    ("synevyr-testkit", Allowed::Any),
    ("xtask", Allowed::Only(&["synevyr-protocol"])),
];

/// Checks the workspace at `root` against the rules.
///
/// # Errors
///
/// Fails listing every dependency that breaks a rule, or when cargo can't read the workspace.
pub(crate) fn verify(root: &Path) -> Result<()> {
    let metadata = MetadataCommand::new()
        .current_dir(root)
        .no_deps()
        .exec()
        .context("could not read the workspace with cargo metadata")?;
    let members: BTreeSet<&str> = metadata.packages.iter().map(|p| p.name.as_str()).collect();
    let graph: Vec<(&str, Vec<&str>)> = metadata
        .packages
        .iter()
        .map(|package| {
            let shipped = package
                .dependencies
                .iter()
                .filter(|dep| !matches!(dep.kind, DependencyKind::Development))
                .map(|dep| dep.name.as_str())
                .filter(|name| members.contains(name))
                .collect();
            (package.name.as_str(), shipped)
        })
        .collect();
    let found = violations(&graph);
    if !found.is_empty() {
        bail!("crate boundaries broken:\n  {}", found.join("\n  "));
    }
    Ok(())
}

/// Every rule `graph` breaks. Each entry is a crate and the workspace crates it depends on
/// outside its dev-dependencies.
#[must_use]
pub(crate) fn violations(graph: &[(&str, Vec<&str>)]) -> Vec<String> {
    let mut found = Vec::new();
    for (name, depends_on) in graph {
        let Some((_, allowed)) = RULES.iter().find(|(rule, _)| rule == name) else {
            found.push(format!(
                "{name} has no row in the dependency rules. Add it to repository-layout.md \
                 and to xtask/src/boundaries.rs"
            ));
            continue;
        };
        let Allowed::Only(permitted) = allowed else {
            continue;
        };
        for dep in depends_on.iter().filter(|dep| !permitted.contains(dep)) {
            found.push(format!("{name} may not depend on {dep}"));
        }
    }
    found
}
