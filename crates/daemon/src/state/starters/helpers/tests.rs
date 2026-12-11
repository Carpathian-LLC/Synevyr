use synevyr_protocol::methods::HELPER_TOOL;

use super::MIGRATION;
use crate::state::Store;
use crate::state::tests::migrated_before;

/// The skill's name, as the migration writes it.
const NAME: &str = "Handing off tasks";

#[tokio::test]
async fn a_new_store_holds_the_handing_off_skill_naming_the_tool_a_model_calls() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open(&folder.path().join("state.db")).unwrap();
    let skills = store.skills().await.unwrap();
    let skill = &skills.iter().find(|info| info.skill.name == NAME).unwrap().skill;
    assert_eq!(skill.category, "Planning");
    assert!(skill.text.contains(&HELPER_TOOL.replace('.', "_")), "{}", skill.text);
}

#[test]
fn the_migration_keeps_a_persons_own_skill_saved_under_the_same_name() {
    let folder = tempfile::tempdir().unwrap();
    let connection = migrated_before(&folder.path().join("state.db"), MIGRATION);
    let mine = "INSERT INTO skills (name, category, description, text, updated_at) \
                VALUES (?1, 'Writing', 'Mine.', 'My own text.', 0)";
    connection.execute(mine, [NAME]).unwrap();
    connection.execute_batch(MIGRATION).unwrap();
    let kept = "SELECT text, starter FROM skills WHERE name = ?1";
    let row: (String, i64) =
        connection.query_row(kept, [NAME], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    assert_eq!(row, ("My own text.".to_owned(), 0));
}
