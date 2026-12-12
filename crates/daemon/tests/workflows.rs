//! Conformance: `workflow.list`, `workflow.get`, `workflow.save`, `workflow.remove` and
//! `workflow.run`, each scoped to a workspace: success, every error, and a run that follows the
//! arrows whose rules match, asks when a rule has the person decide, and stops when asked to.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ApproveRunParams, Arrow, ArrowRule, BoxWork, MAX_BOXES, RunInfo, RunStatus, RunWorkflowParams,
    SavePlaybookParams, SaveWorkflowParams, SaveWorkspaceFileParams, WorkflowBox, WorkflowInfo,
    WorkflowParams, WorkflowSpec,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, WORKSPACE, at, connected_daemon, model_play, playbook_of,
    refusal, watched, workflow_of,
};

/// A daemon whose model always answers `answer`, with the workspace [`WORKSPACE`] and the
/// playbooks `playbooks`, each with one model Play.
async fn lab(answer: &str, playbooks: &[&str]) -> (TestDaemon, Client, FakeProvider) {
    let (daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec![answer.into()])).await;
    for name in playbooks {
        let plays = vec![model_play("Work", &format!("Do the {name} work."))];
        client.save_playbook(&playbook_of(name, &[], plays)).await.unwrap();
    }
    (daemon, client, fake)
}

/// `workflow` saved new in [`WORKSPACE`].
fn saving(workflow: WorkflowSpec) -> SaveWorkflowParams {
    SaveWorkflowParams { workspace: WORKSPACE, workflow, replaces: None }
}

/// `workflow` with an arrow for each of `arrows`: from, to and its rules.
fn joined(mut workflow: WorkflowSpec, arrows: Vec<(u32, u32, Vec<ArrowRule>)>) -> WorkflowSpec {
    workflow.arrows =
        arrows.into_iter().map(|(from, to, rules)| Arrow { from, to, rules }).collect();
    workflow
}

/// Box A, then boxes B and C, each reached by an arrow from A with its own rules.
fn fork(to_b: Vec<ArrowRule>, to_c: Vec<ArrowRule>) -> WorkflowSpec {
    joined(workflow_of("Fork", &["A", "B", "C"]), vec![(0, 1, to_b), (0, 2, to_c)])
}

/// A run of `workflow` in [`WORKSPACE`] on `the lab machine`.
fn run_of(workflow: &str, automatic: bool) -> RunWorkflowParams {
    RunWorkflowParams {
        workspace: WORKSPACE,
        workflow: workflow.into(),
        input: "the lab machine".into(),
        automatic,
        max_turns: None,
    }
}

/// Saves `workflow`, starts a run of it, and watches it until it rests.
async fn ran(client: &mut Client, workflow: WorkflowSpec, automatic: bool) -> RunInfo {
    let name = workflow.name.clone();
    client.save_workflow(&saving(workflow)).await.unwrap();
    let run = client.run_workflow(&run_of(&name, automatic)).await.unwrap();
    watched(client, run.id).await
}

/// Each step of a run by name.
fn names(run: &RunInfo) -> Vec<&str> {
    run.steps.iter().map(|step| step.name.as_str()).collect()
}

/// The workflow `name` in [`WORKSPACE`].
fn named(name: &str) -> WorkflowParams {
    WorkflowParams { workspace: WORKSPACE, name: name.into() }
}

#[tokio::test]
async fn workflow_save_then_list_and_get_return_it_as_saved() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B", "C"]).await;
    let spec = fork(vec![ArrowRule::Always], vec![ArrowRule::Otherwise]);
    let saved = client.save_workflow(&saving(spec.clone())).await.unwrap();
    assert_eq!((saved.workspace, &saved.workflow), (WORKSPACE, &spec));
    let listed = client.workflows(WORKSPACE).await.unwrap().workflows;
    let listed: Vec<_> = listed.into_iter().map(|info| info.workflow).collect();
    assert_eq!(listed, std::slice::from_ref(&spec));
    assert_eq!(client.workflow(&named("Fork")).await.unwrap().workflow, spec);
}

#[tokio::test]
async fn workflow_list_of_a_workspace_no_one_made_is_workspace_not_found() {
    let (_daemon, mut client, _fake) = lab("x", &[]).await;
    let listed = client.workflows(WORKSPACE + 1).await;
    assert_eq!(refusal(listed).0, ErrorCode::WORKSPACE_NOT_FOUND);
}

#[tokio::test]
async fn workflow_save_with_a_blank_name_is_invalid_params_at_name() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let saved = client.save_workflow(&saving(workflow_of(" ", &["A"]))).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/name"));
}

#[tokio::test]
async fn workflow_save_with_two_boxes_of_one_id_is_invalid_params_at_the_second() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let mut spec = workflow_of("Twice", &["A", "A"]);
    spec.boxes[1].id = 0;
    let saved = client.save_workflow(&saving(spec)).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/boxes/1/id"));
}

#[tokio::test]
async fn workflow_save_with_more_boxes_than_a_run_may_visit_is_invalid_params_at_boxes() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let many = vec!["A"; MAX_BOXES + 1];
    let saved = client.save_workflow(&saving(workflow_of("Many", &many))).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/boxes"));
}

#[tokio::test]
async fn workflow_save_with_an_arrow_to_a_box_it_lacks_is_invalid_params_at_that_end() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let spec = joined(workflow_of("Loose", &["A"]), vec![(0, 7, vec![])]);
    let saved = client.save_workflow(&saving(spec)).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/arrows/0/to"));
}

#[tokio::test]
async fn workflow_save_of_a_rule_left_blank_is_invalid_params_at_its_text() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B", "C"]).await;
    let blank = [
        (ArrowRule::ModelDecides { purpose: " ".into() }, "purpose"),
        (ArrowRule::AnswerMentions { words: String::new() }, "words"),
        (ArrowRule::FileExists { file: " ".into() }, "file"),
    ];
    for (rule, field) in blank {
        let saved = client.save_workflow(&saving(fork(vec![], vec![rule]))).await;
        let field = format!("/arrows/1/rules/0/{field}");
        assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, &field));
    }
}

#[tokio::test]
async fn workflow_save_with_a_box_running_no_saved_playbook_is_playbook_not_found_there() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let saved = client.save_workflow(&saving(workflow_of("Ghost", &["A", "Poet"]))).await;
    assert_eq!(refusal(saved), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/boxes/1/playbook"));
}

#[tokio::test]
async fn workflow_save_with_a_name_the_workspace_holds_is_workflow_exists_at_name() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    client.save_workflow(&saving(workflow_of("Audit", &["A"]))).await.unwrap();
    let again = client.save_workflow(&saving(workflow_of("Audit", &["A"]))).await;
    assert_eq!(refusal(again), at(ErrorCode::WORKFLOW_EXISTS, "/name"));
}

#[tokio::test]
async fn workflow_save_replacing_one_the_workspace_lacks_is_workflow_not_found_at_replaces() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let replacing = SaveWorkflowParams {
        replaces: Some("Audit".into()),
        ..saving(workflow_of("Audit", &["A"]))
    };
    let saved = client.save_workflow(&replacing).await;
    assert_eq!(refusal(saved), at(ErrorCode::WORKFLOW_NOT_FOUND, "/replaces"));
}

#[tokio::test]
async fn workflow_save_replacing_another_name_renames_it() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    client.save_workflow(&saving(workflow_of("Audit", &["A"]))).await.unwrap();
    let renaming = SaveWorkflowParams {
        replaces: Some("Audit".into()),
        ..saving(workflow_of("Port audit", &["A"]))
    };
    client.save_workflow(&renaming).await.unwrap();
    let listed = client.workflows(WORKSPACE).await.unwrap().workflows;
    let names: Vec<String> = listed.into_iter().map(|info| info.workflow.name).collect();
    assert_eq!(names, ["Port audit"]);
}

#[tokio::test]
async fn workflow_get_or_remove_of_one_the_workspace_lacks_is_workflow_not_found_at_name() {
    let (_daemon, mut client, _fake) = lab("x", &[]).await;
    let got = client.workflow(&named("Audit")).await;
    assert_eq!(refusal(got), at(ErrorCode::WORKFLOW_NOT_FOUND, "/name"));
    let removed = client.remove_workflow(&named("Audit")).await;
    assert_eq!(refusal(removed), at(ErrorCode::WORKFLOW_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn workflow_remove_deletes_it_and_its_runs_stay() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    let run = ran(&mut client, workflow_of("Audit", &["A"]), false).await;
    client.remove_workflow(&named("Audit")).await.unwrap();
    assert_eq!(client.workflows(WORKSPACE).await.unwrap().workflows, Vec::<WorkflowInfo>::new());
    assert_eq!(
        client.run(run.summary.id).await.unwrap().summary.workflow.as_deref(),
        Some("Audit")
    );
}

#[tokio::test]
async fn workflow_run_of_one_the_workspace_lacks_is_workflow_not_found_at_workflow() {
    let (_daemon, mut client, _fake) = lab("x", &[]).await;
    let started = client.run_workflow(&run_of("Audit", false)).await;
    assert_eq!(refusal(started), at(ErrorCode::WORKFLOW_NOT_FOUND, "/workflow"));
}

#[tokio::test]
async fn workflow_run_of_one_without_boxes_is_invalid_params_at_workflow() {
    let (_daemon, mut client, _fake) = lab("x", &[]).await;
    client.save_workflow(&saving(workflow_of("Empty", &[]))).await.unwrap();
    let started = client.run_workflow(&run_of("Empty", false)).await;
    assert_eq!(refusal(started), at(ErrorCode::INVALID_PARAMS, "/workflow"));
}

#[tokio::test]
async fn workflow_run_runs_each_box_as_a_run_of_its_playbook_down_the_arrows() {
    let (_daemon, mut client, fake) = lab("Ports 22 and 80.", &["A", "B"]).await;
    let chain = joined(workflow_of("Chain", &["A", "B"]), vec![(0, 1, vec![ArrowRule::Always])]);
    let run = ran(&mut client, chain, false).await;
    assert_eq!((run.summary.status, names(&run)), (RunStatus::Succeeded, vec!["A", "B"]));
    assert_eq!(run.summary.workflow.as_deref(), Some("Chain"));
    for step in &run.steps {
        let box_run = client.run(step.run.unwrap()).await.unwrap();
        assert_eq!(box_run.summary.playbook, step.name);
    }
    let asked = fake.completions().iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
    assert!(asked.contains("Do the A work.") && asked.contains("Do the B work."), "{asked}");
}

#[tokio::test]
async fn workflow_run_with_two_arrows_that_match_runs_both_boxes() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B", "C"]).await;
    let run = ran(&mut client, fork(vec![], vec![ArrowRule::Always]), false).await;
    let mut ran_boxes = names(&run);
    ran_boxes.sort_unstable();
    assert_eq!((run.summary.status, ran_boxes), (RunStatus::Succeeded, vec!["A", "B", "C"]));
}

#[tokio::test]
async fn workflow_run_follows_only_the_arrow_whose_words_the_answer_mentions() {
    let (_daemon, mut client, _fake) = lab("One OPEN port.", &["A", "B", "C"]).await;
    let words = |words: &str| vec![ArrowRule::AnswerMentions { words: words.into() }];
    let run = ran(&mut client, fork(words("open port"), words("closed")), false).await;
    assert_eq!(names(&run), ["A", "B"]);
}

#[tokio::test]
async fn workflow_run_takes_the_otherwise_arrow_only_when_no_other_matches() {
    let (_daemon, mut client, _fake) = lab("All closed.", &["A", "B", "C"]).await;
    let mentions = vec![ArrowRule::AnswerMentions { words: "open".into() }];
    let run = ran(&mut client, fork(mentions, vec![ArrowRule::Otherwise]), false).await;
    assert_eq!(names(&run), ["A", "C"]);
}

#[tokio::test]
async fn workflow_run_skips_the_otherwise_arrow_when_another_matches() {
    let (_daemon, mut client, _fake) = lab("One open port.", &["A", "B", "C"]).await;
    let mentions = vec![ArrowRule::AnswerMentions { words: "open".into() }];
    let run = ran(&mut client, fork(mentions, vec![ArrowRule::Otherwise]), false).await;
    assert_eq!(names(&run), ["A", "B"]);
}

#[tokio::test]
async fn workflow_run_follows_a_file_exists_arrow_only_when_the_workspace_holds_the_file() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B", "C"]).await;
    let note =
        SaveWorkspaceFileParams { workspace: WORKSPACE, path: "notes.md".into(), text: "x".into() };
    client.save_workspace_file(&note).await.unwrap();
    let file = |file: &str| vec![ArrowRule::FileExists { file: file.into() }];
    let run = ran(&mut client, fork(file("notes.md"), file("missing.md")), false).await;
    assert_eq!(names(&run), ["A", "B"]);
}

#[tokio::test]
async fn workflow_run_follows_a_model_decides_arrow_only_when_the_model_finds_it_fits() {
    for (met, expected) in [(true, vec!["A", "B"]), (false, vec!["A"])] {
        let said = format!("{{\"met\": {met}, \"reason\": \"The scan found ports.\"}}");
        let (_daemon, mut client, fake) = lab(&said, &["A", "B"]).await;
        let purpose = ArrowRule::ModelDecides { purpose: "The scan found open ports".into() };
        let chain = joined(workflow_of("Judged", &["A", "B"]), vec![(0, 1, vec![purpose])]);
        let run = ran(&mut client, chain, false).await;
        assert_eq!((run.summary.status, names(&run)), (RunStatus::Succeeded, expected));
        let asked = fake.completions().iter().map(ToString::to_string).collect::<String>();
        assert!(asked.contains("The scan found open ports"), "{asked}");
    }
}

#[tokio::test]
async fn workflow_run_with_a_you_decide_arrow_waits_and_follows_it_only_on_an_ok() {
    for (approve, expected) in [(true, vec!["A", "Go to B?", "B"]), (false, vec!["A", "Go to B?"])]
    {
        let (_daemon, mut client, _fake) = lab("x", &["A", "B"]).await;
        let asks = vec![ArrowRule::YouDecide];
        let run =
            ran(&mut client, joined(workflow_of("Ask", &["A", "B"]), vec![(0, 1, asks)]), false)
                .await;
        assert_eq!(run.summary.status, RunStatus::Waiting);
        let id = run.summary.id;
        client.decide_run(&ApproveRunParams { run: id, approve, standing: false }).await.unwrap();
        let done = watched(&mut client, id).await;
        assert_eq!((done.summary.status, names(&done)), (RunStatus::Succeeded, expected));
    }
}

#[tokio::test]
async fn workflow_run_automatic_takes_the_first_you_decide_arrow_and_runs_every_play_unasked() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B", "C"]).await;
    let run =
        ran(&mut client, fork(vec![ArrowRule::YouDecide], vec![ArrowRule::YouDecide]), true).await;
    assert_eq!(
        (run.summary.status, names(&run)),
        (RunStatus::Succeeded, vec!["A", "Go to B?", "B"])
    );
    assert!(run.steps.iter().all(|step| step.automatic), "{:?}", run.steps);
    let box_run = client.run(run.steps[0].run.unwrap()).await.unwrap();
    assert!(box_run.steps.iter().all(|step| step.automatic), "{:?}", box_run.steps);
}

/// A, then a Wait for My OK box, then B.
fn held() -> WorkflowSpec {
    let mut spec = workflow_of("Held", &["A", "B"]);
    spec.boxes.push(WorkflowBox { id: 2, work: BoxWork::Wait, x: 0, y: 0 });
    joined(spec, vec![(0, 2, vec![]), (2, 1, vec![])])
}

#[tokio::test]
async fn workflow_run_with_a_wait_box_waits_and_a_rejection_fails_the_run() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B"]).await;
    let run = ran(&mut client, held(), false).await;
    assert_eq!(
        (run.summary.status, names(&run)),
        (RunStatus::Waiting, vec!["A", "Wait for My OK"])
    );
    let id = run.summary.id;
    client
        .decide_run(&ApproveRunParams { run: id, approve: false, standing: false })
        .await
        .unwrap();
    assert_eq!(watched(&mut client, id).await.summary.status, RunStatus::Failed);
}

#[tokio::test]
async fn workflow_run_automatic_passes_a_wait_box_on_its_own() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B"]).await;
    let run = ran(&mut client, held(), true).await;
    let expected = vec!["A", "Wait for My OK", "B"];
    assert_eq!((run.summary.status, names(&run)), (RunStatus::Succeeded, expected));
}

/// Each step of a run by name, with the box it belongs to.
fn boxes(run: &RunInfo) -> Vec<(&str, Option<u32>)> {
    run.steps.iter().map(|step| (step.name.as_str(), step.workflow_box)).collect()
}

#[tokio::test]
async fn workflow_run_marks_each_box_step_with_its_box() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B"]).await;
    let run = ran(&mut client, held(), true).await;
    let expected = vec![("A", Some(0)), ("Wait for My OK", Some(2)), ("B", Some(1))];
    assert_eq!(boxes(&run), expected);
}

#[tokio::test]
async fn workflow_run_marks_a_step_that_asks_with_the_box_its_arrow_leads_to() {
    let (_daemon, mut client, _fake) = lab("x", &["A", "B", "C"]).await;
    let run =
        ran(&mut client, fork(vec![ArrowRule::YouDecide], vec![ArrowRule::YouDecide]), true).await;
    let expected = vec![("A", Some(0)), ("Go to B?", Some(1)), ("B", Some(1))];
    assert_eq!(boxes(&run), expected);
}

#[tokio::test]
async fn workflow_run_of_a_box_whose_playbook_has_no_plays_fails_naming_it() {
    let (_daemon, mut client, _fake) = lab("x", &[]).await;
    client.save_playbook(&playbook_of("Empty", &[], vec![])).await.unwrap();
    let run = ran(&mut client, workflow_of("Hollow", &["Empty"]), false).await;
    assert_eq!(run.summary.status, RunStatus::Failed);
    assert!(run.summary.error.unwrap().contains("Empty has no Plays"), "{:?}", run.steps);
}

#[tokio::test]
async fn run_cancel_of_a_workflow_run_stops_the_box_run_going() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::Hold(vec![])).await;
    let plays = vec![model_play("Work", "Work slowly.")];
    client.save_playbook(&playbook_of("A", &[], plays)).await.unwrap();
    client.save_workflow(&saving(workflow_of("Slow", &["A"]))).await.unwrap();
    let run = client.run_workflow(&run_of("Slow", true)).await.unwrap();
    fake.reply_held().await;
    let box_run = client.run(run.id).await.unwrap().steps[0].run.unwrap();
    client.cancel_run(run.id).await.unwrap();
    assert_eq!(watched(&mut client, run.id).await.summary.status, RunStatus::Cancelled);
    assert_eq!(watched(&mut client, box_run).await.summary.status, RunStatus::Cancelled);
}

#[tokio::test]
async fn playbook_remove_of_one_a_workflow_runs_is_playbook_in_use_naming_the_workflow() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    client.save_workflow(&saving(workflow_of("Audit", &["A"]))).await.unwrap();
    let removed = client.remove_playbook("A").await;
    let (code, field, message) = synevyr_testkit::refusal_with_message(removed);
    assert_eq!((code, field.as_deref()), (ErrorCode::PLAYBOOK_IN_USE, Some("/name")));
    assert!(message.contains("Audit"), "{message}");
}

#[tokio::test]
async fn playbook_save_renaming_one_a_workflow_runs_carries_the_rename_to_its_box() {
    let (_daemon, mut client, _fake) = lab("x", &["A"]).await;
    client.save_workflow(&saving(workflow_of("Audit", &["A"]))).await.unwrap();
    let plays = vec![model_play("Work", "Do the A work.")];
    let renamed =
        SavePlaybookParams { replaces: Some("A".into()), ..playbook_of("Scan", &[], plays) };
    client.save_playbook(&renamed).await.unwrap();
    let boxes = client.workflow(&named("Audit")).await.unwrap().workflow.boxes;
    assert_eq!(boxes[0].work, BoxWork::Playbook { playbook: "Scan".into() });
}
