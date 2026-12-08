//! Conformance: saving, listing and removing skills, the starters every new daemon has, the
//! skills a playbook includes, and how a chat with that playbook carries each one's know-how.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::Value;
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ChatMessage, CompleteParams, PlaybookSpec, Role, SavePlaybookParams, SaveSkillParams, SkillSpec,
};
use synevyr_testkit::{Reply, TestDaemon, at, connected_daemon, refusal};

fn logs() -> SkillSpec {
    SkillSpec {
        name: "Log reading".into(),
        description: "Reads auth logs".into(),
        text: "Read the newest lines first.".into(),
    }
}

fn new(skill: SkillSpec) -> SaveSkillParams {
    SaveSkillParams { skill, replaces: None }
}

/// A new playbook called Analyst that includes `skills`.
fn analyst(skills: &[&str]) -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: "Analyst".into(),
        description: String::new(),
        instructions: "Show your working.".into(),
        skills: skills.iter().map(|skill| (*skill).to_owned()).collect(),
        tools: vec![],
        preauthorized: vec![],
        model: None,
    };
    SavePlaybookParams { playbook, replaces: None }
}

async fn names(client: &mut Client) -> Vec<String> {
    let skills = client.skills().await.unwrap().skills;
    skills.into_iter().map(|info| info.skill.name).collect()
}

async fn included(client: &mut Client, playbook: &str) -> Vec<String> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let found = playbooks.into_iter().find(|info| info.playbook.name == playbook).unwrap();
    found.playbook.skills
}

#[tokio::test]
async fn skill_list_of_a_new_daemon_is_the_three_starters_each_in_its_starter_playbook() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let skills = client.skills().await.unwrap().skills;
    let listed: Vec<&str> = skills.iter().map(|info| info.skill.name.as_str()).collect();
    assert_eq!(listed, ["Phishing triage", "Plain language", "Source checking"]);
    assert!(skills.iter().all(|info| info.updated_at > 0 && !info.skill.text.is_empty()));
    assert_eq!(included(&mut client, "Writer").await, ["Plain language"]);
    assert_eq!(included(&mut client, "Researcher").await, ["Source checking"]);
    assert_eq!(included(&mut client, "Blue team").await, ["Phishing triage"]);
}

#[tokio::test]
async fn skill_save_keeps_the_skill_trimmed_and_lists_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let spec = SkillSpec {
        name: " Log reading ".into(),
        description: " Reads auth logs ".into(),
        text: "\nRead the newest lines first.\n".into(),
    };
    let saved = client.save_skill(&new(spec)).await.unwrap();
    assert_eq!(saved.skill, logs());
    let expected = ["Log reading", "Phishing triage", "Plain language", "Source checking"];
    assert_eq!(names(&mut client).await, expected);
}

#[tokio::test]
async fn skill_save_refuses_each_wrong_field_at_its_pointer_and_saves_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let cases = [
        (SkillSpec { name: " ".into(), ..logs() }, at(ErrorCode::INVALID_PARAMS, "/name")),
        (
            SkillSpec { description: "Two\nlines".into(), ..logs() },
            at(ErrorCode::INVALID_PARAMS, "/description"),
        ),
        (SkillSpec { text: " ".into(), ..logs() }, at(ErrorCode::INVALID_PARAMS, "/text")),
        (
            SkillSpec { name: "Plain language".into(), ..logs() },
            at(ErrorCode::SKILL_EXISTS, "/name"),
        ),
    ];
    for (spec, expected) in cases {
        assert_eq!(refusal(client.save_skill(&new(spec)).await), expected);
    }
    let renaming = SaveSkillParams { skill: logs(), replaces: Some("  ".into()) };
    let renamed = client.save_skill(&renaming).await;
    assert_eq!(refusal(renamed), at(ErrorCode::INVALID_PARAMS, "/replaces"));
    assert_eq!(names(&mut client).await, ["Phishing triage", "Plain language", "Source checking"]);
}

#[tokio::test]
async fn skill_save_replacing_renames_it_and_every_playbook_that_includes_it_follows() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_playbook(&analyst(&["Plain language"])).await.unwrap();
    let clear = SkillSpec { name: "Clear writing".into(), ..logs() };
    let renaming = SaveSkillParams { skill: clear, replaces: Some("Plain language".into()) };
    client.save_skill(&renaming).await.unwrap();
    assert_eq!(names(&mut client).await, ["Clear writing", "Phishing triage", "Source checking"]);
    assert_eq!(included(&mut client, "Writer").await, ["Clear writing"]);
    assert_eq!(included(&mut client, "Analyst").await, ["Clear writing"]);
}

#[tokio::test]
async fn skill_remove_deletes_it_and_an_unknown_name_is_not_found_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_skill(&new(logs())).await.unwrap();
    client.remove_skill("Log reading").await.unwrap();
    assert_eq!(names(&mut client).await, ["Phishing triage", "Plain language", "Source checking"]);
    let again = client.remove_skill("Log reading").await;
    assert_eq!(refusal(again), at(ErrorCode::SKILL_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn skill_remove_of_one_a_playbook_includes_is_in_use_and_names_the_playbooks() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_playbook(&analyst(&["Plain language"])).await.unwrap();
    let error = client.remove_skill("Plain language").await.unwrap_err();
    let error = error.rpc().unwrap();
    assert_eq!((error.code, error.field()), (ErrorCode::SKILL_IN_USE, Some("/name")));
    assert!(error.message.contains("Analyst, Writer"), "{error}");
    client.remove_playbook("Analyst").await.unwrap();
    client.remove_playbook("Writer").await.unwrap();
    client.remove_skill("Plain language").await.unwrap();
}

#[tokio::test]
async fn playbook_save_keeps_its_skills_trimmed_in_order_each_once() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let skills = [" Source checking ", "Plain language", "Source checking"];
    let saved = client.save_playbook(&analyst(&skills)).await.unwrap();
    assert_eq!(saved.playbook.skills, ["Source checking", "Plain language"]);
}

#[tokio::test]
async fn playbook_save_with_an_unknown_skill_is_skill_not_found_at_its_place() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let params = analyst(&["Plain language", " Plain language", "Poetry"]);
    let saved = client.save_playbook(&params).await;
    assert_eq!(refusal(saved), at(ErrorCode::SKILL_NOT_FOUND, "/skills/2"));
    let playbooks = client.playbooks().await.unwrap().playbooks;
    assert!(playbooks.iter().all(|info| info.playbook.name != "Analyst"), "{playbooks:?}");
}

#[tokio::test]
async fn playbook_save_with_a_blank_skill_is_invalid_params_at_its_place() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let saved = client.save_playbook(&analyst(&["Plain language", "  "])).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/skills/1"));
    let playbooks = client.playbooks().await.unwrap().playbooks;
    assert!(playbooks.iter().all(|info| info.playbook.name != "Analyst"), "{playbooks:?}");
}

#[tokio::test]
async fn session_complete_with_a_playbook_sends_each_skill_after_its_instructions_in_order() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["Hi.".into()])).await;
    client.save_skill(&new(logs())).await.unwrap();
    client.save_playbook(&analyst(&["Log reading", "Plain language"])).await.unwrap();
    let plain = client.skills().await.unwrap().skills;
    let plain = plain.into_iter().find(|info| info.skill.name == "Plain language").unwrap();
    let ask = CompleteParams {
        model: None,
        messages: vec![ChatMessage { role: Role::User, content: "Read this.".into(), echo: None }],
        playbook: Some("Analyst".into()),
    };
    client.complete(&ask, |_| {}, pending()).await.unwrap();
    let body = fake.completions().into_iter().next().unwrap();
    let system = body["messages"][0]["content"].as_str().map(str::to_owned);
    let expected = format!(
        "Show your working.\n\n## Skill: Log reading\n\nRead the newest lines first.\n\n\
         ## Skill: Plain language\n\n{}",
        plain.skill.text
    );
    assert_eq!(system, Some(expected));
    assert_eq!(body["messages"][0]["role"], Value::from("system"));
}
