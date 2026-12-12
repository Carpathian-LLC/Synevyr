//! Conformance: saving, listing and removing skills, the starters every new daemon has, the
//! skills a playbook includes, how a chat with that playbook carries each one's know-how, and
//! turning a skill off in one workspace.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::Value;
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ChatMessage, CompleteParams, CreateWorkspaceParams, PlaybookSpec, Role, SavePlaybookParams,
    SaveSkillParams, SkillSpec, SwitchSkillParams,
};
use synevyr_testkit::{Reply, TestDaemon, WORKSPACE, at, connected_daemon, refusal};

fn logs() -> SkillSpec {
    SkillSpec {
        name: "Log reading".into(),
        description: "Reads auth logs".into(),
        category: "Research".into(),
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
        category: String::new(),
        instructions: "Show your working.".into(),
        skills: skills.iter().map(|skill| (*skill).to_owned()).collect(),
        tools: vec![],
        preauthorized: vec![],
        model: None,
        plays: vec![],
    };
    SavePlaybookParams { playbook, replaces: None, workspace: None }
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
async fn skill_list_of_a_new_daemon_holds_the_first_starters_each_in_its_starter_playbook() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let skills = client.skills().await.unwrap().skills;
    let listed: Vec<(&str, &str)> = skills
        .iter()
        .map(|info| (info.skill.name.as_str(), info.skill.category.as_str()))
        .filter(|(name, _)| ["Claim breakdown", "Plain language", "Source checking"].contains(name))
        .collect();
    let expected = [
        ("Claim breakdown", "Research"),
        ("Plain language", "Writing"),
        ("Source checking", "Research"),
    ];
    assert_eq!(listed, expected);
    assert!(skills.iter().all(|info| info.updated_at > 0 && !info.skill.text.is_empty()));
    assert!(skills.iter().all(|info| !info.skill.category.is_empty()), "{skills:?}");
    let writer = ["Plain language", "Tone change", "Cutting to length", "Headlines and titles"];
    assert_eq!(included(&mut client, "Writer").await, writer);
    let researcher = [
        "Source checking",
        "Source citing",
        "Research question",
        "Search strategy",
        "Reading notes",
        "Source synthesis",
    ];
    assert_eq!(included(&mut client, "Researcher").await, researcher);
    let checker = ["Claim breakdown", "Source checking", "Search strategy"];
    assert_eq!(included(&mut client, "Fact checker").await, checker);
}

#[tokio::test]
async fn skill_save_keeps_the_skill_trimmed_and_lists_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    let spec = SkillSpec {
        name: " Log reading ".into(),
        description: " Reads auth logs ".into(),
        category: " Research ".into(),
        text: "\nRead the newest lines first.\n".into(),
    };
    let saved = client.save_skill(&new(spec)).await.unwrap();
    assert_eq!(saved.skill, logs());
    let mut expected = before;
    expected.push("Log reading".into());
    expected.sort();
    assert_eq!(names(&mut client).await, expected);
    let listed = client.skills().await.unwrap().skills;
    let logs = listed.iter().find(|info| info.skill.name == "Log reading").unwrap();
    assert_eq!(logs.skill.category, "Research");
}

#[tokio::test]
async fn skill_save_with_no_category_keeps_it_uncategorized() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let params = new(SkillSpec { category: String::new(), ..logs() });
    let saved = client.save_skill(&params).await.unwrap();
    assert_eq!(saved.skill.category, "");
}

#[tokio::test]
async fn skill_save_refuses_each_wrong_field_at_its_pointer_and_saves_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    let cases = [
        (SkillSpec { name: " ".into(), ..logs() }, at(ErrorCode::INVALID_PARAMS, "/name")),
        (
            SkillSpec { description: "Two\nlines".into(), ..logs() },
            at(ErrorCode::INVALID_PARAMS, "/description"),
        ),
        (
            SkillSpec { category: "Research\tand more".into(), ..logs() },
            at(ErrorCode::INVALID_PARAMS, "/category"),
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
    assert_eq!(names(&mut client).await, before);
}

#[tokio::test]
async fn skill_save_replacing_renames_it_and_every_playbook_that_includes_it_follows() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    client.save_playbook(&analyst(&["Plain language"])).await.unwrap();
    let clear = SkillSpec { name: "Clear writing".into(), ..logs() };
    let renaming = SaveSkillParams { skill: clear, replaces: Some("Plain language".into()) };
    client.save_skill(&renaming).await.unwrap();
    let mut expected: Vec<String> =
        before.into_iter().filter(|name| name != "Plain language").collect();
    expected.push("Clear writing".into());
    expected.sort();
    assert_eq!(names(&mut client).await, expected);
    let writer = ["Clear writing", "Tone change", "Cutting to length", "Headlines and titles"];
    assert_eq!(included(&mut client, "Writer").await, writer);
    assert_eq!(included(&mut client, "Analyst").await, ["Clear writing"]);
}

#[tokio::test]
async fn skill_remove_deletes_it_and_an_unknown_name_is_not_found_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    client.save_skill(&new(logs())).await.unwrap();
    client.remove_skill("Log reading").await.unwrap();
    assert_eq!(names(&mut client).await, before);
    let again = client.remove_skill("Log reading").await;
    assert_eq!(refusal(again), at(ErrorCode::SKILL_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn skill_remove_takes_it_out_of_every_playbook_that_includes_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_playbook(&analyst(&["Formula building"])).await.unwrap();
    client.remove_skill("Formula building").await.unwrap();
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let analyst = playbooks.iter().find(|info| info.playbook.name == "Analyst").unwrap();
    assert!(analyst.playbook.skills.is_empty(), "{:?}", analyst.playbook.skills);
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
        conversation: None,
        workspace: Some(WORKSPACE),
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

/// A new workspace called Site, made through `client`.
async fn site(client: &mut Client) -> u64 {
    let params = CreateWorkspaceParams { name: "Site".into(), description: String::new() };
    client.create_workspace(&params).await.unwrap().id
}

fn switch(name: &str, workspace: u64, on: bool) -> SwitchSkillParams {
    SwitchSkillParams { name: name.into(), workspace, on }
}

#[tokio::test]
async fn skill_switch_off_shows_on_the_workspace_and_on_takes_it_back() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let site = site(&mut client).await;
    client.switch_skill(&switch("Plain language", site, false)).await.unwrap();
    let listed = client.workspaces().await.unwrap().workspaces;
    let listed = listed.into_iter().find(|info| info.id == site).unwrap();
    assert_eq!(listed.skills_off, ["Plain language"]);
    client.switch_skill(&switch("Plain language", site, true)).await.unwrap();
    let listed = client.workspaces().await.unwrap().workspaces;
    assert!(listed.iter().all(|info| info.skills_off.is_empty()), "{listed:?}");
}

#[tokio::test]
async fn skill_switch_of_an_unknown_skill_or_workspace_is_not_found_at_its_param() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let site = site(&mut client).await;
    let skill = client.switch_skill(&switch("Poetry", site, false)).await;
    assert_eq!(refusal(skill), at(ErrorCode::SKILL_NOT_FOUND, "/name"));
    let workspace = client.switch_skill(&switch("Plain language", site + 1, false)).await;
    assert_eq!(refusal(workspace), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
}

#[tokio::test]
async fn session_complete_in_a_workspace_leaves_out_a_skill_it_turned_off() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["Hi.".into()])).await;
    client.save_skill(&new(logs())).await.unwrap();
    client.save_playbook(&analyst(&["Log reading", "Plain language"])).await.unwrap();
    client.switch_skill(&switch("Plain language", WORKSPACE, false)).await.unwrap();
    let ask = CompleteParams {
        model: None,
        messages: vec![ChatMessage { role: Role::User, content: "Read this.".into(), echo: None }],
        playbook: Some("Analyst".into()),
        conversation: None,
        workspace: Some(WORKSPACE),
    };
    client.complete(&ask, |_| {}, pending()).await.unwrap();
    let body = fake.completions().into_iter().next().unwrap();
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("## Skill: Log reading"), "{system}");
    assert!(!system.contains("Plain language"), "{system}");
}
