use serde_json::{Value, json};
use synevyr_protocol::methods::{MadeIn, SkillSpec};
use synevyr_testkit::FakeCarpathian;

use super::{MAX_MADE_SKILL_CHARS, SkillTool, run};
use crate::account::Account;
use crate::account::tests::signed_in_at;
use crate::fixtures::signed_out_account;
use crate::state::{Removal, Sent, Store};
use crate::tools::Calling;

fn in_chat<'a>(store: &'a Store, account: &'a Account) -> Calling<'a> {
    let made_in = MadeIn::Chat(Some("c-9".into()));
    Calling { store, account, playbook: None, workspace: None, made_in }
}

fn made(name: &str, category: &str) -> Value {
    json!({
        "name": name,
        "description": "Turns a meeting into notes.",
        "category": category,
        "text": "List each decision with who owns it."
    })
}

async fn saved(store: &Store, name: &str, category: &str) {
    let spec = SkillSpec {
        name: name.into(),
        description: format!("{name} things"),
        category: category.into(),
        text: format!("Know {name}."),
    };
    store.save_skill_over(spec, None).await.unwrap().unwrap();
}

fn listed(output: &str) -> Vec<Value> {
    let value: Value = serde_json::from_str(output).unwrap();
    value["skills"].as_array().unwrap().clone()
}

#[tokio::test]
async fn skill_create_saves_a_skill_marked_with_where_it_was_made_in_no_playbook() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    let at = in_chat(&store, &account);
    let output = run(SkillTool::Create, &at, &made("Meeting notes", "Writing")).await.unwrap();
    let output: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(output, json!({ "created": "Meeting notes", "playbooks": [] }));
    let skills = store.skills().await.unwrap();
    let info = skills.iter().find(|info| info.skill.name == "Meeting notes").unwrap();
    assert_eq!(info.made_in, Some(MadeIn::Chat(Some("c-9".into()))));
    assert_eq!(info.skill.category, "Writing");
    assert_eq!(store.remove_skill("Meeting notes").await.unwrap(), Removal::Removed);
}

#[tokio::test]
async fn skill_create_under_a_saved_name_is_refused_and_changes_nothing() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    saved(&store, "Meeting notes", "Writing").await;
    let before = store.skills().await.unwrap();
    let at = in_chat(&store, &account);
    let why = run(SkillTool::Create, &at, &made("Meeting notes", "Data")).await.unwrap_err();
    assert!(why.starts_with("A skill called Meeting notes is already saved"), "{why}");
    assert_eq!(store.skills().await.unwrap(), before);
}

#[tokio::test]
async fn skill_create_in_a_category_whose_level_the_person_lacks_is_refused() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    let before = store.skills().await.unwrap();
    let at = in_chat(&store, &account);
    let skill = made("Port notes", "Security Testing");
    let why = run(SkillTool::Create, &at, &skill).await.unwrap_err();
    assert_eq!(why, "Security Testing isn't open to this person.");
    assert_eq!(store.skills().await.unwrap(), before);
}

#[tokio::test]
async fn skill_create_in_a_category_whose_level_the_person_holds_saves_it() {
    let fake = FakeCarpathian::start().await.unwrap();
    fake.approve_level("red-team");
    let (account, _secrets) = signed_in_at(&fake).await;
    let store = Store::in_memory().unwrap();
    let at = in_chat(&store, &account);
    run(SkillTool::Create, &at, &made("Port notes", "Security Testing")).await.unwrap();
    let skills = store.skills().await.unwrap();
    assert!(skills.iter().any(|info| info.skill.name == "Port notes"));
}

#[tokio::test]
async fn skill_create_holds_the_know_how_to_its_limit() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    let at = in_chat(&store, &account);
    let mut skill = made("Long", "Data");
    skill["text"] = json!("a".repeat(MAX_MADE_SKILL_CHARS + 1));
    let why = run(SkillTool::Create, &at, &skill).await.unwrap_err();
    assert!(why.contains(&format!("past the {MAX_MADE_SKILL_CHARS}")), "{why}");
    skill["text"] = json!("a".repeat(MAX_MADE_SKILL_CHARS));
    run(SkillTool::Create, &at, &skill).await.unwrap();
}

#[tokio::test]
async fn skill_create_with_a_blank_name_or_an_unknown_field_is_refused() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    let at = in_chat(&store, &account);
    let why = run(SkillTool::Create, &at, &made("  ", "Data")).await.unwrap_err();
    assert_eq!(why, "The skill needs a name.");
    let mut extra = made("Notes", "Data");
    extra["playbook"] = json!("Writer");
    let why = run(SkillTool::Create, &at, &extra).await.unwrap_err();
    assert!(why.starts_with("The arguments don't fit skill_create's schema"), "{why}");
}

#[tokio::test]
async fn skill_list_leaves_out_categories_the_person_lacks_and_says_which_a_model_made() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    saved(&store, "Ports", "Security Testing").await;
    let at = in_chat(&store, &account);
    run(SkillTool::Create, &at, &made("Meeting notes", "Writing")).await.unwrap();
    let all = listed(&run(SkillTool::List, &at, &json!({})).await.unwrap());
    let names: Vec<&str> = all.iter().map(|skill| skill["name"].as_str().unwrap()).collect();
    assert!(!names.contains(&"Ports"), "{names:?}");
    let notes = all.iter().find(|skill| skill["name"] == "Meeting notes").unwrap();
    assert_eq!(notes["made_by_model"], json!(true));
    let writing = run(SkillTool::List, &at, &json!({ "category": " writing " })).await;
    let writing = listed(&writing.unwrap());
    assert!(writing.iter().all(|skill| skill["category"] == "Writing"), "{writing:?}");
    assert!(writing.iter().any(|skill| skill["name"] == "Meeting notes"));
}

#[tokio::test]
async fn skill_read_returns_the_know_how_and_answers_a_gated_skill_as_a_missing_one() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    saved(&store, "Notes", "Writing").await;
    saved(&store, "Ports", "Security Testing").await;
    let at = in_chat(&store, &account);
    let read = run(SkillTool::Read, &at, &json!({ "name": "Notes" })).await.unwrap();
    let read: Value = serde_json::from_str(&read).unwrap();
    assert_eq!(read["text"], "Know Notes.");
    let missing = run(SkillTool::Read, &at, &json!({ "name": "Nope" })).await.unwrap_err();
    assert!(missing.starts_with("No skill is called Nope."), "{missing}");
    let gated = run(SkillTool::Read, &at, &json!({ "name": "Ports" })).await.unwrap_err();
    assert_eq!(gated, missing.replace("Nope", "Ports"));
}

#[tokio::test]
async fn skill_list_and_read_leave_out_a_skill_sent_for_a_level_the_person_lacks() {
    let (store, account) = (Store::in_memory().unwrap(), signed_out_account().unwrap());
    let skill = SkillSpec {
        name: "Timeline".into(),
        description: "Orders events.".into(),
        category: "Writing".into(),
        text: "List each event.".into(),
    };
    let sent = Sent { level: "defense-team".into(), item: skill };
    store.keep_carpathian(Vec::new(), vec![sent]).await.unwrap();
    let at = in_chat(&store, &account);
    let all = listed(&run(SkillTool::List, &at, &json!({})).await.unwrap());
    assert!(all.iter().all(|skill| skill["name"] != "Timeline"), "{all:?}");
    let read = run(SkillTool::Read, &at, &json!({ "name": "Timeline" })).await.unwrap_err();
    assert!(read.starts_with("No skill is called Timeline."), "{read}");
}
