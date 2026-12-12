//! Every change to the store's tables, in the order they run. The first four are written here;
//! each later one lives beside the store code it serves.

use super::{
    auto, carpathian, chats, connect, echoes, folded, goal_checks, integrations, library, memories,
    playbooks, plays, runs, skills, starters, steering, suggestions, tools, workflows, workspaces,
};

/// Each migration runs once, in order; `PRAGMA user_version` records how many have run.
pub(super) const MIGRATIONS: &[&str] = &[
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
    plays::REVIEW_MIGRATION,
    chats::MIGRATION,
    carpathian::ACCESS_MIGRATION,
    suggestions::PLAYS_MIGRATION,
    starters::improver::MIGRATION,
    skills::OFF_MIGRATION,
    workflows::BOX_MIGRATION,
];
