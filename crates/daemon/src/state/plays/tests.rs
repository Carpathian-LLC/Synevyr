use synevyr_protocol::methods::{PlayKind, PlaySpec, RunPlaybookParams, StepKind};

use super::{AUTOMATIC_MIGRATION, PlayStart, REVIEW_MIGRATION};
use crate::state::tests::migrated_before;
use crate::state::{RunSetup, Store};

/// A store at the schema from before [`AUTOMATIC_MIGRATION`], changed by `change`, then
/// opened, so the migration runs over what `change` left.
fn opened_after(change: &str) -> (tempfile::TempDir, Store) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    migrated_before(&path, AUTOMATIC_MIGRATION).execute_batch(change).unwrap();
    (folder, Store::open(&path).unwrap())
}

/// Fuzzing, with two model Plays and a wait, and Port Testing, whose second Play runs
/// Fuzzing, as a store from before workflows kept them.
const NESTED: &str = "
    INSERT INTO playbooks (name, description, instructions, model, updated_at)
    VALUES ('Fuzzing', '', 'You fuzz.', NULL, 1), ('Port Testing', '', 'You test.', NULL, 1);
    INSERT INTO plays (playbook, position, name, kind, instructions, runs) VALUES
        ('Fuzzing', 0, 'Pick ports', 'model', 'Pick the ports.', NULL),
        ('Fuzzing', 1, 'Check', 'approval', '', NULL),
        ('Fuzzing', 2, 'Fuzz', 'model', 'Fuzz each port.', NULL),
        ('Port Testing', 0, 'Read ports', 'model', 'Read the ports.', NULL),
        ('Port Testing', 1, 'Fuzz them', 'playbook', '', 'Fuzzing');";

fn play(name: &str, kind: PlayKind, instructions: &str) -> PlaySpec {
    PlaySpec { name: name.into(), kind, instructions: instructions.into(), automatic: false }
}

async fn plays(store: &Store, playbook: &str) -> Vec<PlaySpec> {
    store.playbook(playbook).await.unwrap().unwrap().playbook.plays
}

#[tokio::test]
async fn migration_turns_a_play_that_ran_a_playbook_into_a_model_play_doing_its_work() {
    let (_folder, store) = opened_after(NESTED);
    let doing =
        "Do what the Fuzzing playbook does, in order:\n- Pick the ports.\n- Fuzz each port.";
    let expected = vec![
        play("Read ports", PlayKind::Model, "Read the ports."),
        play("Fuzz them", PlayKind::Model, doing),
    ];
    assert_eq!(plays(&store, "Port Testing").await, expected);
    assert_eq!(plays(&store, "Fuzzing").await.len(), 3);
}

#[tokio::test]
async fn migration_of_a_play_that_ran_a_playbook_without_model_plays_says_to_do_its_work() {
    let (_folder, empty) = opened_after(
        "INSERT INTO playbooks (name, description, instructions, model, updated_at)
         VALUES ('Empty', '', '', NULL, 1), ('Outer', '', '', NULL, 1);
         INSERT INTO plays (playbook, position, name, kind, instructions, runs)
         VALUES ('Outer', 0, 'Run it', 'playbook', '', 'Empty');",
    );
    let only = plays(&empty, "Outer").await;
    assert_eq!(only, vec![play("Run it", PlayKind::Model, "Do what the Empty playbook does.")]);
}

#[tokio::test]
async fn playbook_run_naming_an_automatic_play_marks_only_that_step_automatic() {
    let store = Store::in_memory().unwrap();
    store
        .run(|c| {
            c.execute_batch(
                "INSERT INTO playbooks (name, description, instructions, model, updated_at)
                 VALUES ('Scan', '', '', NULL, 1);
                 INSERT INTO plays (playbook, position, name, kind, instructions, automatic)
                 VALUES ('Scan', 0, 'Look', 'model', 'Look.', 0),
                        ('Scan', 1, 'OK', 'approval', '', 1),
                        ('Scan', 2, 'Write', 'model', 'Write.', 0);",
            )
        })
        .await
        .unwrap();
    let params = RunPlaybookParams {
        playbook: "Scan".into(),
        play: None,
        input: "the lab".into(),
        max_turns: None,
        workspace: None,
        automatic: vec!["Write".into()],
    };
    let started = store.start_playbook_run(&params, "app", RunSetup::default()).await.unwrap();
    let PlayStart::Started(_, steps) = started else { panic!("{started:?}") };
    let automatic: Vec<bool> = steps.iter().map(|step| step.automatic).collect();
    assert_eq!(automatic, [false, true, true]);
    let unknown = RunPlaybookParams { automatic: vec!["Write".into(), "Nope".into()], ..params };
    let refused = store.start_playbook_run(&unknown, "app", RunSetup::default()).await.unwrap();
    assert_eq!(refused, PlayStart::NoAutomatic(1));
}

#[tokio::test]
async fn review_migration_lets_a_store_from_before_it_keep_review_plays_and_steps() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    migrated_before(&path, REVIEW_MIGRATION)
        .execute_batch(
            "INSERT INTO playbooks (name, description, instructions, model, updated_at)
             VALUES ('Scan', '', '', NULL, 1);
             INSERT INTO plays (playbook, position, name, kind, instructions, automatic)
             VALUES ('Scan', 0, 'Look', 'model', 'Look.', 0);",
        )
        .unwrap();
    let store = Store::open(&path).unwrap();
    store
        .run(|c| {
            c.execute_batch(
                "INSERT INTO plays (playbook, position, name, kind, instructions, automatic)
                 VALUES ('Scan', 1, 'Look back', 'review', '', 0);",
            )
        })
        .await
        .unwrap();
    let kinds: Vec<PlayKind> = plays(&store, "Scan").await.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [PlayKind::Model, PlayKind::Review]);
    let params = RunPlaybookParams {
        playbook: "Scan".into(),
        play: None,
        input: "the lab".into(),
        max_turns: None,
        workspace: None,
        automatic: vec![],
    };
    let started = store.start_playbook_run(&params, "app", RunSetup::default()).await.unwrap();
    let PlayStart::Started(_, steps) = started else { panic!("{started:?}") };
    let kinds: Vec<StepKind> = steps.iter().map(|step| step.kind).collect();
    assert_eq!(kinds, [StepKind::Model, StepKind::Review]);
    let check: String =
        store.run(|c| c.query_row("PRAGMA integrity_check", [], |r| r.get(0))).await.unwrap();
    assert_eq!(check, "ok");
}
