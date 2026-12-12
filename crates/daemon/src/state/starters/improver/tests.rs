use synevyr_protocol::methods::PlayKind;

use super::MIGRATION;
use crate::state::Store;
use crate::state::tests::migrated_before;
use crate::tools::Builtin;

/// The playbook's name, as the migration writes it.
const NAME: &str = "Self-improvement";

#[tokio::test]
async fn a_new_store_holds_the_self_improvement_playbook_in_the_library_with_its_plays() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open(&folder.path().join("state.db")).unwrap();
    let info = store.playbook(NAME).await.unwrap().unwrap();
    assert_eq!((info.playbook.category.as_str(), info.workspace), ("Planning", None));
    let plays: Vec<(&str, PlayKind)> =
        info.playbook.plays.iter().map(|play| (play.name.as_str(), play.kind)).collect();
    assert_eq!(
        plays,
        [
            ("Read the Runs", PlayKind::Model),
            ("Plan the Fixes", PlayKind::Model),
            ("Check the Plan", PlayKind::Approval),
            ("Make the Fixes", PlayKind::Model),
            ("Write Up the Changes", PlayKind::Model),
        ]
    );
}

#[tokio::test]
async fn every_tool_the_playbook_offers_is_a_built_in_and_none_is_pre_authorized() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open(&folder.path().join("state.db")).unwrap();
    let info = store.playbook(NAME).await.unwrap().unwrap();
    for tool in &info.playbook.tools {
        assert!(Builtin::called(tool).is_some(), "{tool} isn't a built-in tool");
    }
    for needed in ["runs.list", "skill.edit", "memory.edit", "playbook.edit"] {
        assert!(info.playbook.tools.iter().any(|tool| tool == needed), "{needed} is missing");
    }
    assert!(info.playbook.preauthorized.is_empty());
}

#[test]
fn the_migration_keeps_a_persons_own_playbook_saved_under_the_same_name() {
    let folder = tempfile::tempdir().unwrap();
    let connection = migrated_before(&folder.path().join("state.db"), MIGRATION);
    let mine = "INSERT INTO playbooks (name, category, description, instructions, updated_at) \
                VALUES (?1, 'Writing', 'Mine.', 'My own text.', 0)";
    connection.execute(mine, [NAME]).unwrap();
    connection.execute_batch(MIGRATION).unwrap();
    let kept = "SELECT instructions, starter FROM playbooks WHERE name = ?1";
    let row: (String, i64) =
        connection.query_row(kept, [NAME], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    assert_eq!(row, ("My own text.".to_owned(), 0));
    let plays = "SELECT count(*) FROM plays WHERE playbook = ?1";
    let count: i64 = connection.query_row(plays, [NAME], |row| row.get(0)).unwrap();
    assert_eq!(count, 0);
}
