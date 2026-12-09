//! Conformance: saving, listing and removing playbooks, the starters every new daemon has, and
//! the workflow steps that name a playbook.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    PlaybookSpec, SavePlaybookParams, SaveWorkflowParams, StepKind, StepSpec, WorkflowSpec,
};
use synevyr_testkit::{TestDaemon, at, refusal};

fn analyst() -> PlaybookSpec {
    PlaybookSpec {
        name: "Analyst".into(),
        description: "Works out sums".into(),
        category: "Data".into(),
        instructions: "Show your working.".into(),
        skills: vec![],
        tools: vec!["math.calculate".into(), "time.now".into()],
        preauthorized: vec![],
        model: None,
    }
}

fn new(playbook: PlaybookSpec) -> SavePlaybookParams {
    SavePlaybookParams { playbook, replaces: None }
}

fn step(name: &str, playbook: Option<&str>) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Write it.".into(),
        playbook: playbook.map(str::to_owned),
    }
}

/// A save of a new workflow called `review` with `steps`.
fn workflow(steps: Vec<StepSpec>) -> SaveWorkflowParams {
    let workflow = WorkflowSpec { name: "review".into(), description: String::new(), steps };
    SaveWorkflowParams { workflow, replaces: None }
}

async fn names(client: &mut Client) -> Vec<String> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    playbooks.into_iter().map(|info| info.playbook.name).collect()
}

/// `names` with `removed` taken out and `added` put in, sorted as the list is.
fn changed(names: &[String], removed: &str, added: &str) -> Vec<String> {
    let mut changed: Vec<String> = names.iter().filter(|name| *name != removed).cloned().collect();
    if !added.is_empty() {
        changed.push(added.to_owned());
    }
    changed.sort();
    changed
}

#[tokio::test]
async fn playbook_list_of_a_new_daemon_holds_the_first_starters_by_name_and_category() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let listed: Vec<(&str, &str, usize, usize)> = playbooks
        .iter()
        .filter(|info| ["Blue team", "Researcher", "Writer"].contains(&info.playbook.name.as_str()))
        .map(|info| {
            let spec = &info.playbook;
            (spec.name.as_str(), spec.category.as_str(), spec.tools.len(), spec.preauthorized.len())
        })
        .collect();
    let expected = [
        ("Blue team", "Defense", 4, 0),
        ("Researcher", "Research", 3, 1),
        ("Writer", "Writing", 0, 0),
    ];
    assert_eq!(listed, expected);
    assert!(playbooks.iter().all(|info| info.updated_at > 0), "{playbooks:?}");
    assert!(playbooks.iter().all(|info| !info.playbook.category.is_empty()), "{playbooks:?}");
}

#[tokio::test]
async fn playbook_save_keeps_the_playbook_as_checked_and_lists_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    let mut spec = analyst();
    spec.name = " Analyst ".into();
    spec.category = " Data ".into();
    spec.tools.push("math_calculate".into());
    spec.preauthorized = vec!["time_now".into()];
    spec.model = Some("m1".into());
    let saved = client.save_playbook(&new(spec)).await.unwrap();
    let mut expected = analyst();
    expected.preauthorized = vec!["time.now".into()];
    expected.model = Some("m1".into());
    assert_eq!(saved.playbook, expected);
    assert_eq!(names(&mut client).await, changed(&before, "", "Analyst"));
    let listed = client.playbooks().await.unwrap().playbooks;
    let analyst = listed.iter().find(|info| info.playbook.name == "Analyst").unwrap();
    assert_eq!(analyst.playbook.category, "Data");
}

#[tokio::test]
async fn playbook_save_with_no_category_keeps_it_uncategorized() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut spec = analyst();
    spec.category = String::new();
    let saved = client.save_playbook(&new(spec)).await.unwrap();
    assert_eq!(saved.playbook.category, "");
}

#[tokio::test]
async fn playbook_save_with_a_category_over_more_than_one_line_is_invalid_params_at_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    let mut spec = analyst();
    spec.category = "Data\nAnalysis".into();
    let saved = client.save_playbook(&new(spec)).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/category"));
    assert_eq!(names(&mut client).await, before);
}

#[tokio::test]
async fn playbook_save_with_a_name_another_playbook_holds_is_playbook_exists_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut spec = analyst();
    spec.name = "Writer".into();
    let saved = client.save_playbook(&new(spec)).await;
    assert_eq!(refusal(saved), at(ErrorCode::PLAYBOOK_EXISTS, "/name"));
    let writer = client.playbooks().await.unwrap().playbooks;
    assert!(
        writer.iter().any(|info| info.playbook.name == "Writer" && info.playbook.tools.is_empty())
    );
}

#[tokio::test]
async fn playbook_save_refuses_each_wrong_field_at_its_pointer() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    let mut blank = analyst();
    blank.name = "  ".into();
    let mut unknown = analyst();
    unknown.tools = vec!["time.now".into(), "math.calculate".into(), "files.delete".into()];
    let mut not_offered = analyst();
    not_offered.preauthorized = vec!["web.fetch".into()];
    let mut no_instructions = analyst();
    no_instructions.instructions = String::new();
    let mut blank_tool = analyst();
    blank_tool.tools = vec!["time.now".into(), " ".into()];
    let mut blank_preauthorized = analyst();
    blank_preauthorized.preauthorized = vec![String::new()];
    let cases = [
        (blank, at(ErrorCode::INVALID_PARAMS, "/name")),
        (unknown, at(ErrorCode::TOOL_NOT_FOUND, "/tools/2")),
        (not_offered, at(ErrorCode::INVALID_PARAMS, "/preauthorized/0")),
        (no_instructions, at(ErrorCode::INVALID_PARAMS, "/instructions")),
        (blank_tool, at(ErrorCode::INVALID_PARAMS, "/tools/1")),
        (blank_preauthorized, at(ErrorCode::INVALID_PARAMS, "/preauthorized/0")),
    ];
    for (spec, expected) in cases {
        assert_eq!(refusal(client.save_playbook(&new(spec)).await), expected);
    }
    let mut renaming = new(analyst());
    renaming.replaces = Some("  ".into());
    let renamed = client.save_playbook(&renaming).await;
    assert_eq!(refusal(renamed), at(ErrorCode::INVALID_PARAMS, "/replaces"));
    assert_eq!(names(&mut client).await, before);
}

#[tokio::test]
async fn playbook_save_preauthorizing_a_tool_raised_to_g3_is_refused_at_its_place() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.grade_tool("time.now", synevyr_protocol::methods::Grade::G3).await.unwrap();
    let mut spec = analyst();
    spec.preauthorized = vec!["math.calculate".into(), "time.now".into()];
    let saved = client.save_playbook(&new(spec)).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/preauthorized/1"));
}

#[tokio::test]
async fn playbook_save_replacing_renames_it_and_the_workflow_steps_follow() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    client.save_workflow(&workflow(vec![step("Draft", Some("Writer"))])).await.unwrap();
    let mut editor = analyst();
    editor.name = "Editor".into();
    let mut renaming = new(editor);
    renaming.replaces = Some("Writer".into());
    client.save_playbook(&renaming).await.unwrap();
    assert_eq!(names(&mut client).await, changed(&before, "Writer", "Editor"));
    let workflows = client.workflows().await.unwrap().workflows;
    assert_eq!(workflows[0].steps[0].playbook.as_deref(), Some("Editor"));
}

#[tokio::test]
async fn playbook_remove_deletes_it_and_an_unknown_name_is_not_found_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    client.remove_playbook("Writer").await.unwrap();
    assert_eq!(names(&mut client).await, changed(&before, "Writer", ""));
    let again = client.remove_playbook("Writer").await;
    assert_eq!(refusal(again), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn playbook_remove_of_one_a_workflow_uses_is_in_use_and_names_the_workflow() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&workflow(vec![step("Draft", Some("Writer"))])).await.unwrap();
    let error = client.remove_playbook("Writer").await.unwrap_err();
    let error = error.rpc().unwrap();
    assert_eq!((error.code, error.field()), (ErrorCode::PLAYBOOK_IN_USE, Some("/name")));
    assert!(error.message.contains("review"), "{error}");
    client.remove_workflow("review").await.unwrap();
    client.remove_playbook("Writer").await.unwrap();
}

#[tokio::test]
async fn playbook_starters_stay_removed_and_edited_across_a_restart() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let before = names(&mut client).await;
    client.remove_playbook("Writer").await.unwrap();
    let mut researcher = analyst();
    researcher.name = "Researcher".into();
    let mut editing = new(researcher.clone());
    editing.replaces = Some("Researcher".into());
    client.save_playbook(&editing).await.unwrap();
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let kept: Vec<String> = playbooks.iter().map(|info| info.playbook.name.clone()).collect();
    assert_eq!(kept, changed(&before, "Writer", ""));
    let edited = playbooks.iter().find(|info| info.playbook.name == "Researcher").unwrap();
    assert_eq!(edited.playbook, researcher);
}

#[tokio::test]
async fn workflow_save_with_a_step_naming_no_playbook_is_playbook_not_found_at_that_step() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let steps = vec![step("Draft", Some("Writer")), step("Check", Some("Auditor"))];
    let saved = client.save_workflow(&workflow(steps)).await;
    assert_eq!(refusal(saved), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/steps/1/playbook"));
    assert_eq!(client.workflows().await.unwrap().workflows, []);
}

#[tokio::test]
async fn workflow_save_keeps_each_steps_playbook_and_a_blank_one_means_none() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let steps = vec![step("Draft", Some(" Writer ")), step("Check", Some(" "))];
    let saved = client.save_workflow(&workflow(steps)).await.unwrap();
    let playbooks: Vec<Option<&str>> =
        saved.steps.iter().map(|step| step.playbook.as_deref()).collect();
    assert_eq!(playbooks, [Some("Writer"), None]);
}
