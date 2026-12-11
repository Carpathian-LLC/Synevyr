use std::path::Path;

use synevyr_protocol::methods::{PlayKind, PlaySpec};

use super::MIGRATION;
use crate::state::Store;
use crate::state::tests::migrated_before;

/// A store at `path` from before the fold, with `rows` written into it.
fn old_store(path: &Path, rows: &str) {
    migrated_before(path, MIGRATION).execute_batch(rows).unwrap();
}

const PORTS: &str = "
    INSERT INTO playbooks (name, description, instructions, model, updated_at, category)
    VALUES ('Scanner', 'Scans.', 'Scan only owned hosts.', 'p/old', 0, 'Testing');
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
    VALUES ('Scanner', 0, 'web.fetch', 1);
    INSERT INTO workflows (name, description, updated_at) VALUES ('Ports', 'Port testing.', 5);
    INSERT INTO workflow_steps (workflow, position, name, kind, model, instruction, playbook)
    VALUES ('Ports', 0, 'Read ports', 'model', 'p/m', 'List the open ports.', 'Scanner'),
           ('Ports', 1, 'Wait for my OK', 'approval', NULL, '', NULL),
           ('Ports', 2, 'Read ports', 'model', NULL, 'Again.', NULL);
    INSERT INTO hooks (workflow, event, action, starts, updated_at)
    VALUES ('Ports', 'finished', 'notify', NULL, 0);
    INSERT INTO workspaces (id, name, description, created_at) VALUES (1, 'Acme', '', 0);
    INSERT INTO runs (id, workflow, controller, input, status, started_at, source, workspace)
    VALUES (1, 'Ports', 'app', 'x', 'succeeded', 0, 'workflow', 1);
";

fn play(name: &str, kind: PlayKind, instructions: &str) -> PlaySpec {
    PlaySpec { name: name.into(), kind, instructions: instructions.into(), automatic: false }
}

#[tokio::test]
async fn fold_makes_each_workflow_a_playbook_with_a_play_for_each_step() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    old_store(&path, PORTS);
    let store = Store::open(&path).unwrap();
    let ports = store.playbook("Ports").await.unwrap().unwrap().playbook;
    let plays = [
        play("Read ports", PlayKind::Model, "List the open ports."),
        play("Wait for my OK", PlayKind::Approval, ""),
        play("Read ports (3)", PlayKind::Model, "Again."),
    ];
    assert_eq!(ports.plays, plays);
    assert_eq!(ports.description, "Port testing.");
    assert_eq!(ports.instructions, "Scan only owned hosts.");
    assert_eq!((ports.model.as_deref(), ports.category.as_str()), (Some("p/m"), "Testing"));
    let offered = vec!["web.fetch".to_owned(), "command.run".into()];
    assert_eq!((ports.tools, ports.preauthorized), (offered, vec!["web.fetch".to_owned()]));
}

#[tokio::test]
async fn fold_keeps_each_run_under_its_new_playbook() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    old_store(&path, PORTS);
    let store = Store::open(&path).unwrap();
    let runs = store.runs(Some("Ports".into()), None).await.unwrap();
    assert_eq!(runs.iter().map(|run| run.id).collect::<Vec<_>>(), [1]);
}

#[tokio::test]
async fn fold_workflow_named_like_a_playbook_takes_a_numbered_name() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let rows = "
        INSERT INTO playbooks (name, description, instructions, model, updated_at)
        VALUES ('Draft', 'Mine.', 'Write.', NULL, 0);
        INSERT INTO workflows (name, description, updated_at) VALUES ('Draft', 'Steps.', 0);
        INSERT INTO workflow_steps (workflow, position, name, kind, model, instruction)
        VALUES ('Draft', 0, 'Write', 'model', NULL, 'Write it.');
        INSERT INTO workspaces (id, name, description, created_at) VALUES (1, 'Acme', '', 0);
        INSERT INTO runs (id, workflow, controller, input, status, started_at, source, workspace)
        VALUES (1, 'Draft', 'app', 'x', 'succeeded', 0, 'workflow', 1),
               (2, 'Draft', 'app', 'x', 'succeeded', 0, 'playbook', 1);
    ";
    old_store(&path, rows);
    let store = Store::open(&path).unwrap();
    let mine = store.playbook("Draft").await.unwrap().unwrap().playbook;
    assert_eq!((mine.description.as_str(), mine.plays.len()), ("Mine.", 0));
    let numbered = store.playbook("Draft (1)").await.unwrap().unwrap().playbook;
    assert_eq!(numbered.plays, [play("Write", PlayKind::Model, "Write it.")]);
    let runs = store.runs(Some("Draft (1)".into()), None).await.unwrap();
    assert_eq!(runs.iter().map(|run| run.id).collect::<Vec<_>>(), [1]);
}

/// The workflows that came back later live in a workspace; the folded ones stay playbooks.
#[test]
fn fold_drops_the_old_step_and_hook_tables_and_leaves_no_workflow_behind() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    old_store(&path, PORTS);
    drop(Store::open(&path).unwrap());
    let connection = rusqlite::Connection::open(&path).unwrap();
    let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() };
    let left = count(
        "SELECT COUNT(*) FROM sqlite_schema
         WHERE name IN ('workflow_steps', 'hooks', 'runs_by_workflow')",
    );
    assert_eq!((left, count("SELECT COUNT(*) FROM workflows")), (0, 0));
}
