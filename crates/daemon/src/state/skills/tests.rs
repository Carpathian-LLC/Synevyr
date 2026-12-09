use synevyr_protocol::methods::{SkillInfo, SkillSpec};

use super::MIGRATION;
use crate::state::{MIGRATIONS, Removal, Store};

fn skill(name: &str) -> SkillSpec {
    SkillSpec {
        name: name.into(),
        description: format!("{name} things"),
        category: "Testing".into(),
        text: format!("Know {name}."),
    }
}

fn names(skills: &[SkillInfo]) -> Vec<&str> {
    skills.iter().map(|info| info.skill.name.as_str()).collect()
}

async fn included(store: &Store, playbook: &str) -> Vec<String> {
    store.playbook(playbook).await.unwrap().unwrap().playbook.skills
}

#[tokio::test]
async fn skills_of_a_new_store_are_the_starters_each_included_by_its_starter_playbook() {
    let store = Store::in_memory().unwrap();
    let skills = store.skills().await.unwrap();
    let listed = names(&skills);
    assert!(listed.is_sorted(), "{listed:?}");
    let first = ["Phishing triage", "Plain language", "Source checking"];
    assert!(first.iter().all(|name| listed.contains(name)), "{listed:?}");
    assert!(skills.iter().all(|info| !info.skill.text.is_empty()));
    assert_eq!(included(&store, "Writer").await, ["Plain language"]);
    assert_eq!(included(&store, "Researcher").await, ["Source checking"]);
    assert_eq!(included(&store, "Blue team").await, ["Phishing triage"]);
}

#[tokio::test]
async fn migration_includes_a_starter_skill_only_where_its_playbook_is_still_saved() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let before = MIGRATIONS.iter().position(|sql| *sql == MIGRATION).unwrap();
    let old = rusqlite::Connection::open(&path).unwrap();
    for sql in &MIGRATIONS[..before] {
        old.execute_batch(sql).unwrap();
    }
    old.execute("DELETE FROM playbooks WHERE name = 'Writer'", []).unwrap();
    old.pragma_update(None, "user_version", i64::try_from(before).unwrap()).unwrap();
    drop(old);
    let store = Store::open(&path).unwrap();
    assert!(store.playbook("Writer").await.unwrap().is_none());
    let skills = store.skills().await.unwrap();
    let first = ["Phishing triage", "Plain language", "Source checking"];
    assert!(first.iter().all(|name| names(&skills).contains(name)));
    assert_eq!(included(&store, "Researcher").await, ["Source checking"]);
}

#[tokio::test]
async fn included_skills_are_the_playbooks_skills_in_its_order() {
    let store = Store::in_memory().unwrap();
    store.save_skill_over(skill("Logs"), None).await.unwrap().unwrap();
    let mut blue = store.playbook("Blue team").await.unwrap().unwrap().playbook;
    blue.skills = vec!["Logs".into(), "Phishing triage".into()];
    store.save_playbook(blue, Some("Blue team")).await.unwrap();
    let skills = store.included_skills("Blue team").await.unwrap();
    let order: Vec<&str> = skills.iter().map(|spec| spec.name.as_str()).collect();
    assert_eq!(order, ["Logs", "Phishing triage"]);
    assert_eq!(skills[0], skill("Logs"));
}

#[tokio::test]
async fn save_skill_over_renaming_moves_every_playbook_that_includes_it() {
    let store = Store::in_memory().unwrap();
    let renamed = store.save_skill_over(skill("Clear writing"), Some("Plain language".into()));
    assert_eq!(renamed.await.unwrap().unwrap().skill, skill("Clear writing"));
    assert_eq!(included(&store, "Writer").await, ["Clear writing"]);
    let skills = store.skills().await.unwrap();
    assert!(names(&skills).contains(&"Clear writing"));
    assert!(!names(&skills).contains(&"Plain language"));
}

#[tokio::test]
async fn save_skill_over_a_name_another_skill_holds_changes_nothing() {
    let store = Store::in_memory().unwrap();
    let before = store.skills().await.unwrap();
    assert_eq!(store.save_skill_over(skill("Plain language"), None).await.unwrap(), None);
    let onto = store.save_skill_over(skill("Plain language"), Some("Source checking".into()));
    assert_eq!(onto.await.unwrap(), None);
    assert_eq!(store.skills().await.unwrap(), before);
}

#[tokio::test]
async fn remove_skill_a_playbook_includes_is_in_use_and_names_the_playbooks() {
    let store = Store::in_memory().unwrap();
    let mut researcher = store.playbook("Researcher").await.unwrap().unwrap().playbook;
    researcher.skills.push("Plain language".into());
    store.save_playbook(researcher, Some("Researcher")).await.unwrap();
    let Removal::InUse(users) = store.remove_skill("Plain language").await.unwrap() else {
        panic!("a skill two playbooks include was removed");
    };
    assert!(users.is_sorted(), "{users:?}");
    assert!(users.contains(&"Researcher".to_owned()) && users.contains(&"Writer".to_owned()));
    for user in &users {
        store.remove_playbook(user).await.unwrap();
    }
    assert_eq!(store.remove_skill("Plain language").await.unwrap(), Removal::Removed);
    assert_eq!(store.remove_skill("Plain language").await.unwrap(), Removal::NotFound);
}

#[tokio::test]
async fn playbook_rename_keeps_its_skills() {
    let store = Store::in_memory().unwrap();
    let mut editor = store.playbook("Writer").await.unwrap().unwrap().playbook;
    editor.name = "Editor".into();
    store.save_playbook(editor, Some("Writer")).await.unwrap();
    assert_eq!(included(&store, "Editor").await, ["Plain language"]);
}
