//! Migration 30 and what remote connect keeps in SQLite: the app Carpathian registered this
//! computer as, and the browsers paired with it. Keys and tokens never come here; they live in
//! the keychain.

use rusqlite::{OptionalExtension, params};

use super::columns::{now, unsigned};
use super::{StateError, Store};

/// One row for the registered app while remote connect is on, and one row per paired browser.
pub(super) const MIGRATION: &str = "
    CREATE TABLE remote_connect (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        app_id TEXT NOT NULL,
        organization_id TEXT NOT NULL,
        organization_name TEXT NOT NULL,
        protocol TEXT NOT NULL,
        models INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE TABLE paired_peers (
        peer_id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        sign_key TEXT NOT NULL,
        box_key TEXT NOT NULL,
        paired_at INTEGER NOT NULL
    ) STRICT;
";

/// The app Carpathian registered this computer as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectRow {
    /// The id envelopes address this computer by.
    pub app_id: String,
    /// The organization's id.
    pub organization_id: String,
    /// The organization's name.
    pub organization_name: String,
    /// The local protocol version last reported to Carpathian.
    pub protocol: String,
    /// Whether Carpathian's models are in the model list.
    pub models: bool,
}

/// A paired browser and its public keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerRow {
    /// Carpathian's id for the browser.
    pub peer_id: String,
    /// The name it gave.
    pub name: String,
    /// Its Ed25519 public key, base64url.
    pub sign_key: String,
    /// Its X25519 public key, base64url.
    pub box_key: String,
    /// When it was paired, in seconds since the Unix epoch.
    pub paired_at: u64,
}

impl Store {
    /// The registered app, or `None` while remote connect is off.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn connect_row(&self) -> Result<Option<ConnectRow>, StateError> {
        self.run(|connection| {
            connection
                .query_row(
                    "SELECT app_id, organization_id, organization_name, protocol, models
                     FROM remote_connect WHERE id = 1",
                    [],
                    |row| {
                        Ok(ConnectRow {
                            app_id: row.get(0)?,
                            organization_id: row.get(1)?,
                            organization_name: row.get(2)?,
                            protocol: row.get(3)?,
                            models: row.get(4)?,
                        })
                    },
                )
                .optional()
        })
        .await
    }

    /// Keeps `row` as the registered app, in place of any before it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn save_connect(&self, row: ConnectRow) -> Result<(), StateError> {
        self.run(move |connection| {
            connection.execute(
                "INSERT OR REPLACE INTO remote_connect
                 (id, app_id, organization_id, organization_name, protocol, models)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                params![
                    row.app_id,
                    row.organization_id,
                    row.organization_name,
                    row.protocol,
                    row.models
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// Forgets the registered app and every paired browser.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written, and then changes nothing.
    pub async fn clear_connect(&self) -> Result<(), StateError> {
        self.run(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute("DELETE FROM remote_connect", [])?;
            transaction.execute("DELETE FROM paired_peers", [])?;
            transaction.commit()
        })
        .await
    }

    /// Every paired browser, oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn peers(&self) -> Result<Vec<PeerRow>, StateError> {
        self.run(|connection| {
            let mut statement = connection.prepare(
                "SELECT peer_id, name, sign_key, box_key, paired_at FROM paired_peers
                 ORDER BY paired_at, peer_id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(PeerRow {
                    peer_id: row.get(0)?,
                    name: row.get(1)?,
                    sign_key: row.get(2)?,
                    box_key: row.get(3)?,
                    paired_at: unsigned(row.get(4)?),
                })
            })?;
            rows.collect()
        })
        .await
    }

    /// Records a browser the person paired, replacing an earlier pairing with it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn add_peer(
        &self,
        peer_id: String,
        name: String,
        sign_key: String,
        box_key: String,
    ) -> Result<(), StateError> {
        self.run(move |connection| {
            connection.execute(
                "INSERT OR REPLACE INTO paired_peers (peer_id, name, sign_key, box_key, paired_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![peer_id, name, sign_key, box_key, now()],
            )?;
            Ok(())
        })
        .await
    }

    /// Forgets a paired browser. `false` when none had that id.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_peer(&self, peer_id: String) -> Result<bool, StateError> {
        self.run(move |connection| {
            let removed =
                connection.execute("DELETE FROM paired_peers WHERE peer_id = ?1", [peer_id])?;
            Ok(removed > 0)
        })
        .await
    }

    /// Records whether Carpathian's models are in the model list.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn set_connect_models(&self, on: bool) -> Result<(), StateError> {
        self.run(move |connection| {
            connection.execute("UPDATE remote_connect SET models = ?1 WHERE id = 1", [on])?;
            Ok(())
        })
        .await
    }

    /// Records `protocol` as the version last reported to Carpathian.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn set_connect_protocol(&self, protocol: String) -> Result<(), StateError> {
        self.run(move |connection| {
            connection
                .execute("UPDATE remote_connect SET protocol = ?1 WHERE id = 1", [protocol])?;
            Ok(())
        })
        .await
    }
}
