//! Conformance: playbooks and skills Carpathian sends from `GET /content` once a level is held.
//! They arrive at sign-in with their Plays, carry the level that sent them, can't be changed or
//! removed, and leave the lists again when the person signs out. `content.status` says where
//! the download stands, and `content.refresh` starts one at once.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::time::Duration;

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ContentStatus, PlayKind, PlaySpec, SavePlaybookParams, SaveSkillParams, SkillSpec,
};
use synevyr_testkit::{
    FakeCarpathian, TestDaemon, at, carpathian_daemon, refusal, refusal_with_message,
    sample_content,
};

/// How long a test waits for a download the daemon started to finish.
const SETTLE: Duration = Duration::from_secs(10);

/// The one sentence a person reads whenever Carpathian can't be reached.
const UNREACHABLE: &str =
    "Synevyr couldn't reach Carpathian's servers. Check your connection and try again.";

/// A daemon whose person signed in holding Defense Team, a client of it, and the fake.
async fn defense_team() -> (TestDaemon, Client, FakeCarpathian) {
    let (daemon, mut client, carpathian) = carpathian_daemon().await;
    carpathian.approve_level("defense-team");
    carpathian.sign_in(&mut client).await.unwrap();
    (daemon, client, carpathian)
}

/// Each listed playbook sent by Carpathian, with the level that sent it and its skills.
async fn sent_playbooks(client: &mut Client) -> Vec<(String, String, Vec<String>)> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let sent = playbooks.into_iter().filter_map(|info| {
        let level = info.carpathian_level?;
        Some((info.playbook.name, level, info.playbook.skills))
    });
    sent.collect()
}

/// Each listed skill sent by Carpathian, with the level that sent it.
async fn sent_skills(client: &mut Client) -> Vec<(String, String)> {
    let skills = client.skills().await.unwrap().skills;
    let sent =
        skills.into_iter().filter_map(|info| Some((info.skill.name, info.carpathian_level?)));
    sent.collect()
}

/// The download's status once none is running.
async fn settled(client: &mut Client) -> ContentStatus {
    let polling = async {
        loop {
            let status = client.content_status().await.unwrap();
            if status != ContentStatus::Downloading {
                return status;
            }
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(SETTLE, polling).await.unwrap()
}

/// The counts an up-to-date status holds, or `None` for any other status.
fn counts(status: &ContentStatus) -> Option<(u32, u32)> {
    match status {
        ContentStatus::UpToDate { playbooks, skills, checked_at } if *checked_at > 0 => {
            Some((*playbooks, *skills))
        }
        ContentStatus::UpToDate { .. }
        | ContentStatus::NotDownloaded
        | ContentStatus::Downloading
        | ContentStatus::Failed { .. } => None,
    }
}

/// The fake's default content with `change` made to it.
fn content_with(change: impl FnOnce(&mut Value)) -> Value {
    let mut content = sample_content();
    change(&mut content);
    content
}

#[tokio::test]
async fn sign_in_keeps_the_plays_carpathian_sends_in_order() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let sent = playbooks.into_iter().find(|info| info.playbook.name == "Incident Response");
    let gather = PlaySpec {
        name: "Gather the facts".into(),
        kind: PlayKind::Model,
        instructions: "List what happened, when, and what it touched.".into(),
        automatic: false,
    };
    let wait = PlaySpec {
        name: "Wait for my OK".into(),
        kind: PlayKind::Approval,
        instructions: String::new(),
        automatic: false,
    };
    assert_eq!(sent.unwrap().playbook.plays, [gather, wait]);
}

#[tokio::test]
async fn sign_in_leaves_out_a_playbook_with_a_play_of_another_kind_and_keeps_the_rest() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    let content = content_with(|content| {
        content["playbooks"][0]["plays"][1] =
            json!({"name": "Test the app", "kind": "playbook", "playbook": "Web App Testing"});
    });
    carpathian.configure(|settings| settings.content = content);
    carpathian.approve_level("red-team");
    carpathian.sign_in(&mut client).await.unwrap();
    let playbooks: Vec<String> =
        sent_playbooks(&mut client).await.into_iter().map(|p| p.0).collect();
    assert_eq!(playbooks, ["Web App Testing"]);
    assert_eq!(counts(&settled(&mut client).await), Some((1, 3)));
}

#[tokio::test]
async fn content_status_before_sign_in_is_not_downloaded() {
    let (_daemon, mut client, _carpathian) = carpathian_daemon().await;
    assert_eq!(settled(&mut client).await, ContentStatus::NotDownloaded);
}

#[tokio::test]
async fn content_status_after_sign_in_is_up_to_date_with_what_was_kept() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    assert_eq!(counts(&settled(&mut client).await), Some((1, 2)));
}

#[tokio::test]
async fn content_refresh_without_a_sign_in_is_refused_not_signed_in() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    let (code, _, message) = refusal_with_message(client.refresh_content().await);
    assert_eq!(code, ErrorCode::NOT_SIGNED_IN);
    assert_eq!(
        message,
        "Sign in to Carpathian under Settings to download its playbooks and skills."
    );
    assert!(carpathian.visits().iter().all(|visit| !visit.path.ends_with("/content")));
}

#[tokio::test]
async fn content_refresh_downloads_what_carpathian_changed_since_the_last_download() {
    let (_daemon, mut client, carpathian) = defense_team().await;
    let content = content_with(|content| {
        let skill = json!({
            "id": "log-reading", "level": "defense-team", "name": "Log reading",
            "description": "Reads sign-in logs.", "category": "Defense",
            "instructions": "Read the newest lines first.",
        });
        content["skills"].as_array_mut().unwrap().push(skill);
    });
    carpathian.configure(|settings| settings.content = content);
    assert_eq!(client.refresh_content().await.unwrap(), ContentStatus::Downloading);
    assert_eq!(counts(&settled(&mut client).await), Some((1, 3)));
    let skills = sent_skills(&mut client).await;
    assert!(skills.contains(&("Log reading".to_owned(), "defense-team".to_owned())), "{skills:?}");
}

#[tokio::test]
async fn content_refresh_with_carpathian_unreachable_fails_saying_so_and_keeps_what_it_held() {
    let (_daemon, mut client, carpathian) = defense_team().await;
    carpathian.configure(|settings| settings.offline = true);
    client.refresh_content().await.unwrap();
    let failed = ContentStatus::Failed { problem: UNREACHABLE.to_owned() };
    assert_eq!(settled(&mut client).await, failed);
    assert_eq!(sent_playbooks(&mut client).await.len(), 1);
}

#[tokio::test]
async fn sign_out_notes_nothing_downloaded() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    client.sign_out().await.unwrap();
    assert_eq!(client.content_status().await.unwrap(), ContentStatus::NotDownloaded);
}

#[tokio::test]
async fn sign_in_with_a_level_held_lists_only_that_level_s_content_from_carpathian() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    let playbook = ("Incident Response".to_owned(), "defense-team".to_owned());
    let skills = vec!["Incident timeline".to_owned(), "Severity rating".to_owned()];
    assert_eq!(sent_playbooks(&mut client).await, [(playbook.0, playbook.1, skills)]);
    let expected = [("Incident timeline", "defense-team"), ("Scope check", "defense-team")];
    let expected = expected.map(|(name, level)| (name.to_owned(), level.to_owned()));
    assert_eq!(sent_skills(&mut client).await, expected);
}

#[tokio::test]
async fn playbook_save_and_remove_of_content_from_carpathian_are_refused_as_read_only() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    let mut playbook = client.playbooks().await.unwrap().playbooks;
    playbook.retain(|info| info.carpathian_level.is_some());
    let spec = playbook.pop().unwrap().playbook;
    let replaces = Some("Incident Response".to_owned());
    let save = SavePlaybookParams { playbook: spec, replaces, workspace: None };
    assert_eq!(refusal(client.save_playbook(&save).await), at(ErrorCode::READ_ONLY, "/replaces"));
    let removed = client.remove_playbook("Incident Response").await;
    assert_eq!(refusal(removed), at(ErrorCode::READ_ONLY, "/name"));
    assert_eq!(sent_playbooks(&mut client).await.len(), 1);
}

#[tokio::test]
async fn skill_save_and_remove_of_content_from_carpathian_are_refused_as_read_only() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    let mut skills = client.skills().await.unwrap().skills;
    skills.retain(|info| info.skill.name == "Scope check");
    let skill = skills.pop().unwrap().skill;
    let save = SaveSkillParams { skill, replaces: Some("Scope check".to_owned()) };
    assert_eq!(refusal(client.save_skill(&save).await), at(ErrorCode::READ_ONLY, "/replaces"));
    let removed = client.remove_skill("Scope check").await;
    assert_eq!(refusal(removed), at(ErrorCode::READ_ONLY, "/name"));
}

#[tokio::test]
async fn sign_out_hides_content_from_carpathian_and_it_fails_as_an_unknown_name_does() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    client.sign_out().await.unwrap();
    assert_eq!(sent_playbooks(&mut client).await, []);
    assert_eq!(sent_skills(&mut client).await, []);
    let removed = client.remove_skill("Scope check").await;
    assert_eq!(refusal(removed), at(ErrorCode::SKILL_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn skill_save_in_a_gated_category_without_its_level_is_refused_at_the_category() {
    let (_daemon, mut client, _carpathian) = carpathian_daemon().await;
    let skill = SkillSpec {
        name: "Log reading".into(),
        description: "Reads sign-in logs.".into(),
        category: "Defense".into(),
        text: "Read the newest lines first.".into(),
    };
    let save = SaveSkillParams { skill, replaces: None };
    assert_eq!(refusal(client.save_skill(&save).await), at(ErrorCode::INVALID_PARAMS, "/category"));
}
