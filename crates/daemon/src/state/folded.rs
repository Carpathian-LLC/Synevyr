//! Workflows and hooks, which a playbook's Plays replaced. A new store still runs the
//! migration that made the hooks table, so every store reaches the same schema, and then
//! [`MIGRATION`] folds each workflow into a playbook and drops both.

#[cfg(test)]
mod tests;

/// The hooks table and the columns that said which hook started a run (migration 21).
/// [`MIGRATION`] drops them.
pub(super) const HOOKS_MIGRATION: &str = "
    CREATE TABLE hooks (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        workflow   TEXT NOT NULL REFERENCES workflows(name) ON DELETE CASCADE,
        event      TEXT NOT NULL CHECK (event IN ('finished', 'failed', 'waiting')),
        action     TEXT NOT NULL CHECK (action IN ('notify', 'run')),
        starts     TEXT REFERENCES workflows(name) ON DELETE CASCADE,
        updated_at INTEGER NOT NULL,
        CHECK ((action = 'run') = (starts IS NOT NULL))
    ) STRICT;
    CREATE INDEX hooks_by_workflow ON hooks (workflow, event);
    CREATE INDEX hooks_by_start ON hooks (starts);
    ALTER TABLE runs ADD COLUMN hook INTEGER;
    ALTER TABLE runs ADD COLUMN hook_run INTEGER CHECK ((hook IS NULL) = (hook_run IS NULL));
";

/// Migration 29. Each workflow becomes a playbook with a Play for each of its steps, in
/// order. It keeps the workflow's name, or takes `name (n)` when a playbook already holds it,
/// and takes the instructions, tools, skills and category of the playbook its first step used,
/// and the model its first step asked for. A step's own playbook or model past that is lost,
/// since a Play takes on the playbook it's in. Its runs follow the new name. Hooks go with the
/// workflows they hung on, and a run's `workflow` column becomes `playbook`.
pub(super) const MIGRATION: &str = "
    CREATE TEMP TABLE folded (
        workflow TEXT PRIMARY KEY NOT NULL,
        playbook TEXT NOT NULL UNIQUE,
        uses     TEXT
    );
    INSERT INTO folded (workflow, playbook, uses)
    SELECT w.name,
           CASE WHEN EXISTS (SELECT 1 FROM playbooks p WHERE p.name = w.name)
                THEN w.name || ' (' || w.rowid || ')' ELSE w.name END,
           (SELECT s.playbook FROM workflow_steps s
            WHERE s.workflow = w.name AND s.playbook IS NOT NULL ORDER BY s.position LIMIT 1)
    FROM workflows w;
    INSERT INTO playbooks (name, description, instructions, model, updated_at, category)
    SELECT f.playbook, w.description,
           COALESCE((SELECT p.instructions FROM playbooks p WHERE p.name = f.uses), ''),
           COALESCE((SELECT s.model FROM workflow_steps s
                     WHERE s.workflow = w.name AND s.model IS NOT NULL
                     ORDER BY s.position LIMIT 1),
                    (SELECT p.model FROM playbooks p WHERE p.name = f.uses)),
           w.updated_at,
           COALESCE((SELECT p.category FROM playbooks p WHERE p.name = f.uses), '')
    FROM folded f JOIN workflows w ON w.name = f.workflow;
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
    SELECT f.playbook, t.position, t.tool, t.preauthorized
    FROM folded f JOIN playbook_tools t ON t.playbook = f.uses;
    INSERT INTO playbook_skills (playbook, position, skill)
    SELECT f.playbook, k.position, k.skill
    FROM folded f JOIN playbook_skills k ON k.playbook = f.uses;
    -- Two steps of one workflow could share a name; two Plays of one playbook can't.
    INSERT INTO plays (playbook, position, name, kind, instructions, runs)
    SELECT f.playbook, s.position,
           CASE WHEN EXISTS (SELECT 1 FROM workflow_steps d
                             WHERE d.workflow = s.workflow AND d.name = s.name
                               AND d.position < s.position)
                THEN s.name || ' (' || (s.position + 1) || ')' ELSE s.name END,
           s.kind,
           CASE s.kind WHEN 'approval' THEN '' ELSE s.instruction END,
           NULL
    FROM workflow_steps s JOIN folded f ON f.workflow = s.workflow;
    UPDATE runs SET workflow = (SELECT f.playbook FROM folded f WHERE f.workflow = runs.workflow)
    WHERE source = 'workflow' AND workflow IN (SELECT workflow FROM folded);
    UPDATE playbooks SET instructions = REPLACE(instructions, 'a workflow run''s output',
                                                'a run''s output')
    WHERE starter = 1;
    DROP INDEX runs_by_workflow;
    ALTER TABLE runs DROP COLUMN hook_run;
    ALTER TABLE runs DROP COLUMN hook;
    ALTER TABLE runs DROP COLUMN source;
    ALTER TABLE runs RENAME COLUMN workflow TO playbook;
    CREATE INDEX runs_by_playbook ON runs (playbook, id);
    DROP TABLE hooks;
    DROP TABLE workflow_steps;
    DROP TABLE workflows;
    DROP TABLE temp.folded;
";
