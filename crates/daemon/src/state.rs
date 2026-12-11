//! The daemon's state store: one SQLite file in the home folder, migrated on startup.
//!
//! Tables are in Boyce-Codd normal form. Keys live in the OS keychain, wire formats in the catalog.

mod auto;
mod carpathian;
mod columns;
mod connect;
mod echoes;
mod folded;
mod goal_checks;
mod integrations;
mod library;
mod memories;
mod playbooks;
mod plays;
mod runs;
mod skills;
mod starters;
mod steering;
mod suggestions;
#[cfg(test)]
mod tests;
mod tools;
mod workflows;
mod workspaces;

pub use carpathian::{Held, Sent};
pub use connect::{ConnectRow, PeerRow};
pub use integrations::{IntegrationRow, ServerRow, ToolRow};
pub use memories::Suggestion;
pub use playbooks::{Placement, PlaybookSave, Removal};
pub use plays::{MAX_PLAYS, PlayStart};
pub use runs::{Deleted, HelperRun, INTERRUPTED, RunPlan, RunSetup, StepResult, StepSpec};
pub use suggestions::{Keep, SuggestionDraft, editable_text};
pub use tools::{CallAt, StoredCall, StoredRound};
pub use workflows::WorkflowSave;
pub use workspaces::{Numbered, WorkspaceRename, WorkspaceRow};

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};

/// Each migration runs once, in order; `PRAGMA user_version` records how many have run.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE providers (
        name     TEXT PRIMARY KEY NOT NULL,
        catalog  TEXT NOT NULL,
        base_url TEXT NOT NULL
    ) STRICT;
    CREATE TABLE provider_models (
        provider TEXT NOT NULL REFERENCES providers(name) ON DELETE CASCADE,
        model    TEXT NOT NULL,
        PRIMARY KEY (provider, model)
    ) STRICT;
",
    "
    CREATE TABLE workflows (
        name        TEXT PRIMARY KEY NOT NULL,
        description TEXT NOT NULL,
        updated_at  INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE workflow_steps (
        workflow    TEXT NOT NULL REFERENCES workflows(name) ON DELETE CASCADE,
        position    INTEGER NOT NULL CHECK (position >= 0),
        name        TEXT NOT NULL,
        kind        TEXT NOT NULL CHECK (kind IN ('model', 'approval')),
        model       TEXT,
        instruction TEXT NOT NULL,
        PRIMARY KEY (workflow, position)
    ) STRICT;
    -- A run keeps its workflow's name, not a reference, so deleting a workflow keeps its
    -- history. Its steps are copied in, because the workflow can change after it ran.
    CREATE TABLE runs (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        workflow    TEXT NOT NULL,
        controller  TEXT NOT NULL,
        input       TEXT NOT NULL,
        status      TEXT NOT NULL
                    CHECK (status IN ('running', 'waiting', 'succeeded', 'failed', 'cancelled')),
        error       TEXT,
        started_at  INTEGER NOT NULL,
        finished_at INTEGER
    ) STRICT;
    CREATE INDEX runs_by_workflow ON runs (workflow, id);
    CREATE TABLE run_steps (
        run             INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
        position        INTEGER NOT NULL CHECK (position >= 0),
        name            TEXT NOT NULL,
        kind            TEXT NOT NULL CHECK (kind IN ('model', 'approval')),
        requested_model TEXT,
        status          TEXT NOT NULL CHECK (status IN
                            ('pending', 'running', 'waiting', 'done', 'failed', 'skipped')),
        provider        TEXT,
        model           TEXT,
        output          TEXT NOT NULL,
        error           TEXT,
        started_at      INTEGER,
        finished_at     INTEGER,
        PRIMARY KEY (run, position)
    ) STRICT;
",
    "
    -- A run waiting for approval goes on after a restart, so each step keeps its instruction.
    ALTER TABLE run_steps ADD COLUMN instruction TEXT NOT NULL DEFAULT '';
    -- A run already waiting has no instructions kept. Marked running, the startup repair right
    -- after this ends it as interrupted, as it ended every waiting run before.
    UPDATE runs SET status = 'running' WHERE status = 'waiting';
",
    "
    -- Only a grade raised above a tool's floor is kept; a tool without a row runs at its floor.
    CREATE TABLE tool_grades (
        tool  TEXT PRIMARY KEY NOT NULL,
        grade TEXT NOT NULL CHECK (grade IN ('G0', 'G1', 'G2', 'G3'))
    ) STRICT;
    -- Models that refused the tools offered to them, so they're asked without tools from then on.
    CREATE TABLE models_without_tools (
        provider TEXT NOT NULL REFERENCES providers(name) ON DELETE CASCADE,
        model    TEXT NOT NULL,
        PRIMARY KEY (provider, model)
    ) STRICT;
    -- Each round of a model step that called tools: the provider and model that answered it,
    -- the text around the calls, then each call, so a run waiting on a call picks its
    -- conversation back up after a restart.
    CREATE TABLE step_rounds (
        run      INTEGER NOT NULL,
        position INTEGER NOT NULL,
        round    INTEGER NOT NULL CHECK (round >= 0),
        provider TEXT NOT NULL,
        model    TEXT NOT NULL,
        text     TEXT NOT NULL,
        PRIMARY KEY (run, position, round),
        FOREIGN KEY (run, position) REFERENCES run_steps(run, position) ON DELETE CASCADE
    ) STRICT;
    CREATE TABLE step_calls (
        run         INTEGER NOT NULL,
        position    INTEGER NOT NULL,
        round       INTEGER NOT NULL,
        seq         INTEGER NOT NULL CHECK (seq >= 0),
        provider_id TEXT NOT NULL,
        called      TEXT NOT NULL,
        tool        TEXT NOT NULL,
        arguments   TEXT NOT NULL,
        grade       TEXT NOT NULL CHECK (grade IN ('G0', 'G1', 'G2', 'G3')),
        status      TEXT NOT NULL CHECK (status IN
                        ('pending', 'waiting', 'running', 'done', 'failed', 'declined', 'stopped')),
        result      TEXT,
        PRIMARY KEY (run, position, round, seq),
        FOREIGN KEY (run, position, round) REFERENCES step_rounds(run, position, round)
            ON DELETE CASCADE
    ) STRICT;
",
    playbooks::MIGRATION,
    integrations::MIGRATION,
    skills::MIGRATION,
    memories::MIGRATION,
    echoes::MIGRATION,
    tools::STEP_TOOLS_MIGRATION,
    starters::CATEGORY_MIGRATION,
    starters::general::MIGRATION,
    starters::recon::MIGRATION,
    starters::web::MIGRATION,
    starters::review::MIGRATION,
    steering::MIGRATION,
    workspaces::MIGRATION,
    starters::FLAG_MIGRATION,
    goal_checks::MIGRATION,
    suggestions::MIGRATION,
    folded::HOOKS_MIGRATION,
    auto::MIGRATION,
    starters::MERGE_MIGRATION,
    skills::MADE_IN_MIGRATION,
    starters::retired::MIGRATION,
    carpathian::MIGRATION,
    workspaces::CREATED_MIGRATION,
    plays::MIGRATION,
    folded::MIGRATION,
    connect::MIGRATION,
    starters::everyday::MIGRATION,
    starters::plays::MIGRATION,
    plays::AUTOMATIC_MIGRATION,
    workflows::MIGRATION,
    starters::wider::MIGRATION,
    tools::ROUND_NOTE_MIGRATION,
    memories::PROJECT_MIGRATION,
    library::MIGRATION,
    starters::unattended::MIGRATION,
    runs::helpers::MIGRATION,
    starters::helpers::MIGRATION,
    playbooks::COMMAND_MIGRATION,
];

/// The state store failed.
#[derive(Debug, thiserror::Error)]
pub enum StateError {
    /// SQLite reported an error.
    #[error("the state store failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The store's file was written by a newer Synevyr.
    #[error("the state store is from a newer Synevyr (schema {found}, this build knows {known})")]
    TooNew {
        /// The schema version on disk.
        found: usize,
        /// The newest schema this build knows.
        known: usize,
    },
    /// The background thread running a query stopped.
    #[error("the state store's worker stopped: {0}")]
    Worker(String),
}

/// A configured provider as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderRow {
    /// Its name, unique among providers.
    pub name: String,
    /// The catalog entry it was added from.
    pub catalog: String,
    /// Where it's reached.
    pub base_url: String,
    /// The models it last reported, sorted.
    pub models: Vec<String>,
}

/// A handle to the store. Cloning shares one connection.
#[derive(Clone)]
pub struct Store {
    connection: Arc<Mutex<Connection>>,
}

impl Store {
    /// Opens the store at `path`, creating it and running every pending migration.
    ///
    /// # Errors
    ///
    /// Fails when the file can't be opened, a migration fails, or a newer Synevyr wrote it.
    pub fn open(path: &Path) -> Result<Self, StateError> {
        Self::migrated(Connection::open(path)?)
    }

    /// A store held in memory, for tests.
    ///
    /// # Errors
    ///
    /// Fails only when SQLite can't allocate the database.
    pub fn in_memory() -> Result<Self, StateError> {
        Self::migrated(Connection::open_in_memory()?)
    }

    fn migrated(mut connection: Connection) -> Result<Self, StateError> {
        connection.pragma_update(None, "foreign_keys", true)?;
        starters::retired::register_digest(&connection)?;
        let done: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        // A negative version was never written by Synevyr, so it is as unknown as a newer one.
        let done = usize::try_from(done).unwrap_or(usize::MAX);
        if done > MIGRATIONS.len() {
            return Err(StateError::TooNew { found: done, known: MIGRATIONS.len() });
        }
        for (version, sql) in (1_i64..).zip(MIGRATIONS).skip(done) {
            let transaction = connection.transaction()?;
            transaction.execute_batch(sql)?;
            transaction.pragma_update(None, "user_version", version)?;
            transaction.commit()?;
        }
        runs::tidy_runs(&mut connection)?;
        Ok(Self { connection: Arc::new(Mutex::new(connection)) })
    }

    /// Runs `query` on a blocking thread, since SQLite calls block.
    async fn run<T, F>(&self, query: F) -> Result<T, StateError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, rusqlite::Error> + Send + 'static,
    {
        let connection = Arc::clone(&self.connection);
        tokio::task::spawn_blocking(move || {
            // A panic mid-query rolls its transaction back, so the connection is still sound.
            let mut guard = connection.lock().unwrap_or_else(PoisonError::into_inner);
            query(&mut guard)
        })
        .await
        .map_err(|e| StateError::Worker(e.to_string()))?
        .map_err(StateError::from)
    }

    /// Every provider, by name, with its models.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn providers(&self) -> Result<Vec<ProviderRow>, StateError> {
        self.run(|connection| {
            let mut statement = connection
                .prepare("SELECT name, catalog, base_url FROM providers ORDER BY name")?;
            let rows = statement
                .query_map([], |row| {
                    Ok(ProviderRow {
                        name: row.get(0)?,
                        catalog: row.get(1)?,
                        base_url: row.get(2)?,
                        models: Vec::new(),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows.into_iter()
                .map(|mut row| {
                    row.models = models_of(connection, &row.name)?;
                    Ok(row)
                })
                .collect()
        })
        .await
    }

    /// Adds `row` and its models. Returns `false` when a provider with that name exists.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn insert_provider(&self, row: ProviderRow) -> Result<bool, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let exists = transaction
                .query_row("SELECT 1 FROM providers WHERE name = ?1", [&row.name], |_| Ok(()))
                .optional()?
                .is_some();
            if exists {
                return Ok(false);
            }
            transaction.execute(
                "INSERT INTO providers (name, catalog, base_url) VALUES (?1, ?2, ?3)",
                params![row.name, row.catalog, row.base_url],
            )?;
            write_models(&transaction, &row.name, &row.models)?;
            transaction.commit()?;
            Ok(true)
        })
        .await
    }

    /// Replaces the models `provider` offers. A provider that no longer exists is left alone.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn replace_models(
        &self,
        provider: &str,
        models: Vec<String>,
    ) -> Result<(), StateError> {
        let provider = provider.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute("DELETE FROM provider_models WHERE provider = ?1", [&provider])?;
            let exists = transaction
                .query_row("SELECT 1 FROM providers WHERE name = ?1", [&provider], |_| Ok(()))
                .optional()?
                .is_some();
            if exists {
                write_models(&transaction, &provider, &models)?;
            }
            transaction.commit()
        })
        .await
    }

    /// Removes a provider and its models. Returns `false` when there was none by that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_provider(&self, name: &str) -> Result<bool, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            Ok(connection.execute("DELETE FROM providers WHERE name = ?1", [&name])? > 0)
        })
        .await
    }
}

fn models_of(connection: &Connection, provider: &str) -> Result<Vec<String>, rusqlite::Error> {
    let mut statement = connection
        .prepare("SELECT model FROM provider_models WHERE provider = ?1 ORDER BY model")?;
    statement.query_map([provider], |row| row.get(0))?.collect()
}

fn write_models(
    connection: &Connection,
    provider: &str,
    models: &[String],
) -> Result<(), rusqlite::Error> {
    let mut statement = connection
        .prepare("INSERT OR IGNORE INTO provider_models (provider, model) VALUES (?1, ?2)")?;
    for model in models {
        statement.execute(params![provider, model])?;
    }
    Ok(())
}
