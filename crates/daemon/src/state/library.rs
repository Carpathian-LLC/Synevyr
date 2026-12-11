//! The Playbook Library's migration and rules: which playbooks belong to a workspace, and which
//! workspace playbook is a copy of a Library playbook. A copy keeps a digest of the Library
//! playbook as it copied it, so a later change there shows, and a save that writes the same
//! content again, as Carpathian's does each time it sends, doesn't.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sha2::{Digest, Sha256};
use synevyr_protocol::methods::PlaybookSpec;

use super::columns::{key, unsigned};

/// The workspace each playbook belongs to, and the Library playbook each copy follows. Every
/// playbook saved before stays in the Playbook Library. Removing a workspace deletes its
/// playbooks, and deleting a Library playbook leaves its copies with nothing to follow.
pub(super) const MIGRATION: &str = "
    ALTER TABLE playbooks ADD COLUMN workspace INTEGER
        REFERENCES workspaces(id) ON DELETE CASCADE;
    ALTER TABLE playbooks ADD COLUMN copied_from TEXT
        REFERENCES playbooks(name) ON UPDATE CASCADE ON DELETE SET NULL;
    ALTER TABLE playbooks ADD COLUMN copied_digest TEXT;
    CREATE INDEX playbooks_by_workspace ON playbooks (workspace);
    CREATE INDEX playbooks_by_source ON playbooks (copied_from);
";

/// Where a playbook sits, and what it's a copy of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Place {
    /// Its workspace, or `None` in the Playbook Library.
    pub(super) workspace: Option<u64>,
    /// The Library playbook it's a copy of.
    pub(super) copied_from: Option<String>,
    /// The digest of that Library playbook when it was copied or last updated.
    pub(super) copied_digest: Option<String>,
}

/// Where the playbook `name` sits, or `None` when there's no such playbook.
pub(super) fn place_of(connection: &Connection, name: &str) -> rusqlite::Result<Option<Place>> {
    connection
        .query_row(
            "SELECT workspace, copied_from, copied_digest FROM playbooks WHERE name = ?1",
            [name],
            |row| {
                let workspace: Option<i64> = row.get(0)?;
                Ok(Place {
                    workspace: workspace.map(unsigned),
                    copied_from: row.get(1)?,
                    copied_digest: row.get(2)?,
                })
            },
        )
        .optional()
}

/// Puts the new playbook `name` in `workspace`, or leaves it in the Playbook Library for
/// `None`.
pub(super) fn place(
    transaction: &Transaction<'_>,
    name: &str,
    workspace: Option<u64>,
) -> rusqlite::Result<()> {
    transaction.execute(
        "UPDATE playbooks SET workspace = ?2 WHERE name = ?1",
        params![name, workspace.map(key)],
    )?;
    Ok(())
}

/// Ties `copy` to `source`, the playbook it was copied from, when one of the two is in the
/// Playbook Library and the other in a workspace: the workspace one then follows the Library
/// one, from the Library one's content now. Two playbooks in the Library, or in workspaces,
/// stay apart.
pub(super) fn link(
    transaction: &Transaction<'_>,
    copy: &str,
    source: &str,
) -> rusqlite::Result<()> {
    let (Some(copied), Some(original)) =
        (place_of(transaction, copy)?, place_of(transaction, source)?)
    else {
        return Ok(());
    };
    let (follower, library) = match (copied.workspace, original.workspace) {
        (Some(_), None) => (copy, source),
        (None, Some(_)) => (source, copy),
        _ => return Ok(()),
    };
    let Some(spec) = super::playbooks::spec_of(transaction, library)? else {
        return Ok(());
    };
    transaction.execute(
        "UPDATE playbooks SET copied_from = ?2, copied_digest = ?3 WHERE name = ?1",
        params![follower, library, digest(&spec)?],
    )?;
    Ok(())
}

/// Whether the Library playbook `source` changed since a copy took the content `copied`
/// digests. A source that's gone has nothing to bring.
pub(super) fn behind(
    connection: &Connection,
    source: &str,
    copied: Option<&str>,
) -> rusqlite::Result<bool> {
    let Some(spec) = super::playbooks::spec_of(connection, source)? else {
        return Ok(false);
    };
    Ok(copied != Some(digest(&spec)?.as_str()))
}

/// The SHA-256 of what `spec` holds besides its name, in lowercase hex.
fn digest(spec: &PlaybookSpec) -> rusqlite::Result<String> {
    let content = PlaybookSpec { name: String::new(), ..spec.clone() };
    let bytes = serde_json::to_vec(&content)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    Ok(crate::tools::text::codec::hex(&Sha256::digest(bytes)))
}
