use synevyr_protocol::methods::{MadeIn, SkillInfo, SkillSpec, StepKind};

use super::MIGRATION;
use crate::fixtures::spec;
use crate::state::{MIGRATIONS, Removal, RunSetup, Store};

/// The skills the starter Writer includes, in the order a new store holds them.
const WRITER: [&str; 4] =
    ["Plain language", "Tone change", "Cutting to length", "Headlines and titles"];

/// The skills the starter Researcher includes, in the order a new store holds them.
const RESEARCHER: [&str; 6] = [
    "Source checking",
    "Source citing",
    "Research question",
    "Search strategy",
    "Reading notes",
    "Source synthesis",
];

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
    let first = ["Plain language", "Source checking"];
    assert!(first.iter().all(|name| listed.contains(name)), "{listed:?}");
    assert!(!listed.contains(&"Phishing triage"), "{listed:?}");
    assert!(skills.iter().all(|info| !info.skill.text.is_empty()));
    assert_eq!(included(&store, "Writer").await, WRITER);
    assert_eq!(included(&store, "Researcher").await, RESEARCHER);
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
    let first = ["Plain language", "Source checking"];
    assert!(first.iter().all(|name| names(&skills).contains(name)));
    assert_eq!(included(&store, "Researcher").await, RESEARCHER);
}

#[tokio::test]
async fn included_skills_are_the_playbooks_skills_in_its_order() {
    let store = Store::in_memory().unwrap();
    store.save_skill_over(skill("Logs"), None).await.unwrap().unwrap();
    let mut researcher = store.playbook("Researcher").await.unwrap().unwrap().playbook;
    researcher.skills = vec!["Logs".into(), "Source checking".into()];
    store.save_playbook(researcher, Some("Researcher")).await.unwrap();
    let skills = store.included_skills("Researcher").await.unwrap();
    let order: Vec<&str> = skills.iter().map(|info| info.skill.name.as_str()).collect();
    assert_eq!(order, ["Logs", "Source checking"]);
    assert_eq!(skills[0].skill, skill("Logs"));
}

#[tokio::test]
async fn save_skill_over_renaming_moves_every_playbook_that_includes_it() {
    let store = Store::in_memory().unwrap();
    let renamed = store.save_skill_over(skill("Clear writing"), Some("Plain language".into()));
    assert_eq!(renamed.await.unwrap().unwrap().skill, skill("Clear writing"));
    let writer = ["Clear writing", "Tone change", "Cutting to length", "Headlines and titles"];
    assert_eq!(included(&store, "Writer").await, writer);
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

/// The number of a run of a one-Play playbook, so a skill can name the run it was made in.
async fn a_run(store: &Store) -> u64 {
    store.save_playbook(spec("Draft", &[("Write", StepKind::Model)]), None).await.unwrap();
    let started = store.start_with("Draft", "cli", "the input", RunSetup::default()).await;
    started.unwrap().0.id
}

fn listed<'a>(skills: &'a [SkillInfo], name: &str) -> &'a SkillInfo {
    skills.iter().find(|info| info.skill.name == name).unwrap()
}

#[tokio::test]
async fn create_skill_lists_it_with_the_run_or_chat_that_made_it_in_no_playbook() {
    let store = Store::in_memory().unwrap();
    let run = a_run(&store).await;
    let made = store.create_skill(skill("Logs"), MadeIn::Run(run)).await.unwrap().unwrap();
    assert_eq!((made.skill, made.made_in), (skill("Logs"), Some(MadeIn::Run(run))));
    let chat = MadeIn::Chat(Some("c-1".into()));
    store.create_skill(skill("Notes"), chat.clone()).await.unwrap().unwrap();
    store.create_skill(skill("Lists"), MadeIn::Chat(None)).await.unwrap().unwrap();
    let skills = store.skills().await.unwrap();
    assert_eq!(listed(&skills, "Notes").made_in, Some(chat));
    assert_eq!(listed(&skills, "Lists").made_in, Some(MadeIn::Chat(None)));
    assert_eq!(listed(&skills, "Plain language").made_in, None);
    let in_use = store.remove_skill("Logs").await.unwrap();
    assert_eq!(in_use, Removal::Removed, "a playbook included the skill a model made");
}

#[tokio::test]
async fn create_skill_under_a_taken_name_changes_nothing() {
    let store = Store::in_memory().unwrap();
    let before = store.skills().await.unwrap();
    let taken = store.create_skill(skill("Plain language"), MadeIn::Chat(None)).await.unwrap();
    assert_eq!(taken, None);
    assert_eq!(store.skills().await.unwrap(), before);
}

#[tokio::test]
async fn a_persons_edit_or_rename_of_a_skill_a_model_made_keeps_where_it_was_made() {
    let store = Store::in_memory().unwrap();
    let run = a_run(&store).await;
    store.create_skill(skill("Logs"), MadeIn::Run(run)).await.unwrap().unwrap();
    let mut edited = skill("Log reading");
    edited.text = "Read the newest line first.".into();
    let saved = store.save_skill_over(edited, Some("Logs".into())).await.unwrap().unwrap();
    assert_eq!(saved.made_in, Some(MadeIn::Run(run)));
    let own = store.save_skill_over(skill("Mine"), None).await.unwrap().unwrap();
    assert_eq!(own.made_in, None);
}

#[tokio::test]
async fn playbook_rename_keeps_its_skills() {
    let store = Store::in_memory().unwrap();
    let mut editor = store.playbook("Writer").await.unwrap().unwrap().playbook;
    editor.name = "Editor".into();
    store.save_playbook(editor, Some("Writer")).await.unwrap();
    assert_eq!(included(&store, "Editor").await, WRITER);
}
