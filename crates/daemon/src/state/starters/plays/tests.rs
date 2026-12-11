use synevyr_protocol::methods::{PlayKind, PlaySpec, StepKind};

use super::MIGRATION;
use crate::state::tests::migrated_before;
use crate::state::{RunSetup, Store};

/// Every starter playbook the migration gives Plays.
const STARTERS: [&str; 12] = [
    "Comparison analyst",
    "Data analyst",
    "Executive summary writer",
    "Fact checker",
    "Query writer",
    "Remediation planner",
    "Report writer",
    "Researcher",
    "Spreadsheet helper",
    "Summarizer",
    "Technical writer",
    "Writer",
];

/// The fewest and the most Plays a starter holds.
const FEWEST_PLAYS: usize = 3;
const MOST_PLAYS: usize = 6;

/// The Plays the migration gives Writer, by name.
const WRITER: [&str; 4] =
    ["Plan the Piece", "Check the Plan", "Write the Draft", "Edit for the Reader"];

/// A store at the schema from before the migration, changed by `change`, then opened, so the
/// migration runs over what `change` left.
fn opened_after(change: &str) -> (tempfile::TempDir, Store) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    migrated_before(&path, MIGRATION).execute_batch(change).unwrap();
    let store = Store::open(&path).unwrap();
    (folder, store)
}

async fn plays(store: &Store, playbook: &str) -> Vec<PlaySpec> {
    store.playbook(playbook).await.unwrap().unwrap().playbook.plays
}

async fn names(store: &Store, playbook: &str) -> Vec<String> {
    plays(store, playbook).await.into_iter().map(|play| play.name).collect()
}

async fn skills(store: &Store, playbook: &str) -> Vec<String> {
    store.playbook(playbook).await.unwrap().unwrap().playbook.skills
}

#[tokio::test]
async fn migration_gives_every_untouched_starter_its_plays_starting_with_the_model() {
    let (_folder, store) = opened_after("");
    for playbook in STARTERS {
        let plays = plays(&store, playbook).await;
        assert!((FEWEST_PLAYS..=MOST_PLAYS).contains(&plays.len()), "{playbook}: {plays:?}");
        assert_eq!(plays.first().map(|play| play.kind), Some(PlayKind::Model), "{playbook}");
    }
    assert_eq!(names(&store, "Writer").await, WRITER);
}

#[tokio::test]
async fn migration_keeps_the_plays_and_skills_of_a_starter_a_person_gave_plays() {
    let (_folder, store) = opened_after(
        "INSERT INTO plays (playbook, position, name, kind, instructions, runs)
         VALUES ('Researcher', 0, 'Look it up', 'model', 'Find the answer.', NULL);",
    );
    assert_eq!(names(&store, "Researcher").await, ["Look it up"]);
    let researcher = [
        "Source checking",
        "Research question",
        "Search strategy",
        "Reading notes",
        "Source synthesis",
    ];
    assert_eq!(skills(&store, "Researcher").await, researcher);
    assert_eq!(names(&store, "Writer").await, WRITER);
}

#[tokio::test]
async fn migration_leaves_a_playbook_not_flagged_as_a_starter_as_it_was() {
    let (_folder, store) =
        opened_after("UPDATE playbooks SET starter = 0 WHERE name = 'Data analyst';");
    assert_eq!(names(&store, "Data analyst").await, Vec::<String>::new());
    assert_eq!(skills(&store, "Data analyst").await, ["Data quality checks", "Summary statistics"]);
    let query = ["Plan the Query", "Check the Plan", "Write the Query", "Review the Query"];
    assert_eq!(names(&store, "Query writer").await, query);
}

#[tokio::test]
async fn every_starter_play_passes_the_save_check_and_its_run_waits_for_an_ok() {
    let store = Store::in_memory().unwrap();
    for playbook in STARTERS {
        let plays = plays(&store, playbook).await;
        assert_eq!(crate::plays::checked(playbook, plays.clone()).unwrap(), plays);
        let started = store.start_with(playbook, "test", "notes", RunSetup::default()).await;
        let (_run, steps) = started.unwrap();
        assert!(steps.iter().any(|step| step.kind == StepKind::Approval), "{playbook}");
    }
}

#[tokio::test]
async fn migration_includes_the_everyday_skills_a_starter_it_gives_plays_uses() {
    let store = Store::in_memory().unwrap();
    let researcher = [
        "Source checking",
        "Source citing",
        "Research question",
        "Search strategy",
        "Reading notes",
        "Source synthesis",
    ];
    assert_eq!(skills(&store, "Researcher").await, researcher);
    let data = [
        "Data quality checks",
        "Summary statistics",
        "Dataset overview",
        "Outlier spotting",
        "Chart choice",
        "Trend reading",
        "Percent change",
    ];
    assert_eq!(skills(&store, "Data analyst").await, data);
    let remediation = ["Remediation plan", "Severity rating", "Patch priority"];
    assert_eq!(skills(&store, "Remediation planner").await, remediation);
}
