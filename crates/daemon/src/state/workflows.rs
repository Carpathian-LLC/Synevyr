//! Each workspace's workflows: boxes that run a playbook or wait for a person's OK, where each
//! sits on the canvas, and arrows from box to box, each with the rules a run checks before it
//! takes the arrow. `runs` records a workflow's run as it goes.

#[cfg(test)]
mod tests;

mod runs;

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use synevyr_protocol::methods::{
    Arrow, ArrowRule, BoxWork, WorkflowBox, WorkflowInfo, WorkflowSpec,
};

use super::columns::{key, now, unsigned};
use super::{StateError, Store};

/// The workflow tables, the workflow a run ran, and the run a workflow's box started. A box
/// holds back the playbook it runs from being deleted, and follows its rename.
pub(super) const MIGRATION: &str = "
    CREATE TABLE workflows (
        workspace   INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        name        TEXT NOT NULL,
        description TEXT NOT NULL,
        updated_at  INTEGER NOT NULL,
        PRIMARY KEY (workspace, name)
    ) STRICT;
    -- A box with no playbook waits for a person's OK.
    CREATE TABLE workflow_boxes (
        workspace INTEGER NOT NULL,
        workflow  TEXT NOT NULL,
        id        INTEGER NOT NULL CHECK (id >= 0),
        playbook  TEXT REFERENCES playbooks(name) ON UPDATE CASCADE,
        x         INTEGER NOT NULL,
        y         INTEGER NOT NULL,
        PRIMARY KEY (workspace, workflow, id),
        FOREIGN KEY (workspace, workflow) REFERENCES workflows(workspace, name)
            ON DELETE CASCADE ON UPDATE CASCADE
    ) STRICT;
    CREATE INDEX workflow_boxes_by_playbook ON workflow_boxes (playbook);
    CREATE TABLE workflow_arrows (
        workspace INTEGER NOT NULL,
        workflow  TEXT NOT NULL,
        position  INTEGER NOT NULL CHECK (position >= 0),
        source    INTEGER NOT NULL,
        target    INTEGER NOT NULL,
        PRIMARY KEY (workspace, workflow, position),
        FOREIGN KEY (workspace, workflow, source)
            REFERENCES workflow_boxes(workspace, workflow, id)
            ON DELETE CASCADE ON UPDATE CASCADE,
        FOREIGN KEY (workspace, workflow, target)
            REFERENCES workflow_boxes(workspace, workflow, id)
            ON DELETE CASCADE ON UPDATE CASCADE
    ) STRICT;
    -- `text` holds what the rule checks for: a purpose, words or a file, and empty for the rest.
    CREATE TABLE arrow_rules (
        workspace INTEGER NOT NULL,
        workflow  TEXT NOT NULL,
        arrow     INTEGER NOT NULL,
        position  INTEGER NOT NULL CHECK (position >= 0),
        kind      TEXT NOT NULL CHECK (kind IN ('always', 'model_decides', 'you_decide',
                                                'answer_mentions', 'file_exists', 'otherwise')),
        text      TEXT NOT NULL,
        PRIMARY KEY (workspace, workflow, arrow, position),
        FOREIGN KEY (workspace, workflow, arrow)
            REFERENCES workflow_arrows(workspace, workflow, position)
            ON DELETE CASCADE ON UPDATE CASCADE
    ) STRICT;
    ALTER TABLE runs ADD COLUMN workflow TEXT;
    ALTER TABLE run_steps ADD COLUMN started_run INTEGER REFERENCES runs(id);
";

/// The box of its workflow each step of a workflow's run belongs to, so a run's map can show
/// where the run is. Steps from before have none.
pub(super) const BOX_MIGRATION: &str = "ALTER TABLE run_steps ADD COLUMN box INTEGER";

/// What saving a workflow did. A refused save changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowSave {
    /// It's saved, as the store now holds it.
    Saved(Box<WorkflowInfo>),
    /// Another workflow in the workspace holds the name.
    NameTaken,
    /// No workflow in the workspace holds the name it replaces.
    NotFound,
    /// The box at this index runs a playbook the store doesn't hold.
    NoPlaybook(usize),
}

impl Store {
    /// Every workflow in workspace `workspace`, by name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn workflows(&self, workspace: u64) -> Result<Vec<WorkflowInfo>, StateError> {
        self.run(move |connection| {
            let names: Vec<String> = connection
                .prepare("SELECT name FROM workflows WHERE workspace = ?1 ORDER BY name")?
                .query_map([key(workspace)], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            names
                .iter()
                .filter_map(|name| workflow_info(connection, key(workspace), name).transpose())
                .collect()
        })
        .await
    }

    /// The workflow called `name` in workspace `workspace`, or `None` when there's none.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn workflow(
        &self,
        workspace: u64,
        name: &str,
    ) -> Result<Option<WorkflowInfo>, StateError> {
        let name = name.to_owned();
        self.run(move |connection| workflow_info(connection, key(workspace), &name)).await
    }

    /// Saves `spec` in workspace `workspace` as an edit of the workflow saved as `replaces`,
    /// renaming it when the names differ, or as a new workflow when `replaces` is `None`. Its
    /// boxes, arrows and rules replace the ones saved before. Runs keep the name they ran with.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn save_workflow(
        &self,
        workspace: u64,
        spec: WorkflowSpec,
        replaces: Option<String>,
    ) -> Result<WorkflowSave, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let workspace = key(workspace);
            let taken = |name: &str| has_workflow(&transaction, workspace, name);
            if let Some(old) = &replaces
                && !taken(old)?
            {
                return Ok(WorkflowSave::NotFound);
            }
            if replaces.as_deref() != Some(spec.name.as_str()) && taken(&spec.name)? {
                return Ok(WorkflowSave::NameTaken);
            }
            if let Some(at) = missing_playbook(&transaction, &spec.boxes)? {
                return Ok(WorkflowSave::NoPlaybook(at));
            }
            let old = replaces.as_deref().unwrap_or(&spec.name);
            transaction.execute(
                "DELETE FROM workflows WHERE workspace = ?1 AND name = ?2",
                params![workspace, old],
            )?;
            insert_workflow(&transaction, workspace, &spec)?;
            let saved = workflow_info(&transaction, workspace, &spec.name)?;
            transaction.commit()?;
            Ok(saved.map_or(WorkflowSave::NotFound, |info| WorkflowSave::Saved(Box::new(info))))
        })
        .await
    }

    /// Deletes the workflow called `name` from workspace `workspace`, and says whether there
    /// was one. Its runs stay in the history.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_workflow(&self, workspace: u64, name: &str) -> Result<bool, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            connection
                .execute(
                    "DELETE FROM workflows WHERE workspace = ?1 AND name = ?2",
                    params![key(workspace), name],
                )
                .map(|removed| removed > 0)
        })
        .await
    }
}

/// Whether workspace `workspace` holds a workflow called `name`.
fn has_workflow(
    transaction: &Transaction<'_>,
    workspace: i64,
    name: &str,
) -> Result<bool, rusqlite::Error> {
    transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM workflows WHERE workspace = ?1 AND name = ?2)",
        params![workspace, name],
        |row| row.get(0),
    )
}

/// The index of the first box that runs a playbook the store doesn't hold, if any.
fn missing_playbook(
    transaction: &Transaction<'_>,
    boxes: &[WorkflowBox],
) -> Result<Option<usize>, rusqlite::Error> {
    let mut statement =
        transaction.prepare("SELECT EXISTS (SELECT 1 FROM playbooks WHERE name = ?1)")?;
    for (at, workflow_box) in boxes.iter().enumerate() {
        let BoxWork::Playbook { playbook } = &workflow_box.work else {
            continue;
        };
        if !statement.query_row([playbook], |row| row.get::<_, bool>(0))? {
            return Ok(Some(at));
        }
    }
    Ok(None)
}

/// Writes `spec` with its boxes, arrows and rules into workspace `workspace`.
fn insert_workflow(
    transaction: &Transaction<'_>,
    workspace: i64,
    spec: &WorkflowSpec,
) -> Result<(), rusqlite::Error> {
    let name = &spec.name;
    transaction.execute(
        "INSERT INTO workflows (workspace, name, description, updated_at) VALUES (?1, ?2, ?3, ?4)",
        params![workspace, name, spec.description, now()],
    )?;
    for workflow_box in &spec.boxes {
        let playbook = match &workflow_box.work {
            BoxWork::Playbook { playbook } => Some(playbook),
            BoxWork::Wait => None,
        };
        transaction.execute(
            "INSERT INTO workflow_boxes (workspace, workflow, id, playbook, x, y)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![workspace, name, workflow_box.id, playbook, workflow_box.x, workflow_box.y],
        )?;
    }
    for (position, arrow) in (0_i64..).zip(&spec.arrows) {
        transaction.execute(
            "INSERT INTO workflow_arrows (workspace, workflow, position, source, target)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![workspace, name, position, arrow.from, arrow.to],
        )?;
        for (at, rule) in (0_i64..).zip(&arrow.rules) {
            let (kind, text) = rule_text(rule);
            transaction.execute(
                "INSERT INTO arrow_rules (workspace, workflow, arrow, position, kind, text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![workspace, name, position, at, kind, text],
            )?;
        }
    }
    Ok(())
}

/// The workflow called `name` in workspace `workspace`, read whole, or `None` when there's
/// none.
pub(super) fn workflow_info(
    connection: &Connection,
    workspace: i64,
    name: &str,
) -> Result<Option<WorkflowInfo>, rusqlite::Error> {
    let found: Option<(String, i64)> = connection
        .query_row(
            "SELECT description, updated_at FROM workflows WHERE workspace = ?1 AND name = ?2",
            params![workspace, name],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((description, updated_at)) = found else {
        return Ok(None);
    };
    let boxes = connection
        .prepare(
            "SELECT id, playbook, x, y FROM workflow_boxes
             WHERE workspace = ?1 AND workflow = ?2 ORDER BY id",
        )?
        .query_map(params![workspace, name], |row| {
            let playbook: Option<String> = row.get(1)?;
            let work = playbook.map_or(BoxWork::Wait, |playbook| BoxWork::Playbook { playbook });
            Ok(WorkflowBox { id: row.get(0)?, work, x: row.get(2)?, y: row.get(3)? })
        })?
        .collect::<Result<_, _>>()?;
    let arrows = arrows_of(connection, workspace, name)?;
    let workflow = WorkflowSpec { name: name.to_owned(), description, boxes, arrows };
    let (workspace, updated_at) = (unsigned(workspace), unsigned(updated_at));
    Ok(Some(WorkflowInfo { workspace, workflow, updated_at }))
}

/// The arrows of the workflow called `name` in workspace `workspace`, in order, each with its
/// rules in order.
fn arrows_of(
    connection: &Connection,
    workspace: i64,
    name: &str,
) -> Result<Vec<Arrow>, rusqlite::Error> {
    let mut rules: HashMap<i64, Vec<ArrowRule>> = HashMap::new();
    let mut statement = connection.prepare(
        "SELECT arrow, kind, text FROM arrow_rules
         WHERE workspace = ?1 AND workflow = ?2 ORDER BY arrow, position",
    )?;
    let mut rows = statement.query(params![workspace, name])?;
    while let Some(row) = rows.next()? {
        let rule = rule_of(&row.get::<_, String>(1)?, row.get(2)?);
        rules.entry(row.get(0)?).or_default().push(rule);
    }
    connection
        .prepare(
            "SELECT position, source, target FROM workflow_arrows
             WHERE workspace = ?1 AND workflow = ?2 ORDER BY position",
        )?
        .query_map(params![workspace, name], |row| {
            let rules = rules.remove(&row.get::<_, i64>(0)?).unwrap_or_default();
            Ok(Arrow { from: row.get(1)?, to: row.get(2)?, rules })
        })?
        .collect()
}

/// A rule as its row holds it: the kind its table's CHECK constraint allows, and what it
/// checks for, or empty.
fn rule_text(rule: &ArrowRule) -> (&'static str, &str) {
    match rule {
        ArrowRule::Always => ("always", ""),
        ArrowRule::ModelDecides { purpose } => ("model_decides", purpose),
        ArrowRule::YouDecide => ("you_decide", ""),
        ArrowRule::AnswerMentions { words } => ("answer_mentions", words),
        ArrowRule::FileExists { file } => ("file_exists", file),
        ArrowRule::Otherwise => ("otherwise", ""),
    }
}

/// The rule a row holds. The table's CHECK constraint allows only the kinds [`rule_text`]
/// writes.
fn rule_of(kind: &str, text: String) -> ArrowRule {
    match kind {
        "model_decides" => ArrowRule::ModelDecides { purpose: text },
        "you_decide" => ArrowRule::YouDecide,
        "answer_mentions" => ArrowRule::AnswerMentions { words: text },
        "file_exists" => ArrowRule::FileExists { file: text },
        "otherwise" => ArrowRule::Otherwise,
        _ => ArrowRule::Always,
    }
}
