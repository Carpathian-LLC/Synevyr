//! Conformance: the Plays a playbook holds, and `playbook.run`, which runs them in order or
//! runs one of them, stopping at each one that waits for an OK unless it runs automatically.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CallGrant, CallStatus, Grade, PlayKind, PlaySpec, PlaybookSpec, RunPlaybookParams, RunStatus,
    SavePlaybookParams, StepKind, StepStatus,
};
use synevyr_testkit::{Reply, TestDaemon, WORKSPACE, at, connected_daemon, refusal, watched};

fn model(name: &str) -> PlaySpec {
    PlaySpec {
        name: name.into(),
        kind: PlayKind::Model,
        instructions: format!("{name}, then say what you found."),
        automatic: false,
    }
}

fn wait(name: &str) -> PlaySpec {
    PlaySpec {
        name: name.into(),
        kind: PlayKind::Approval,
        instructions: String::new(),
        automatic: false,
    }
}

/// `play`, saved to run automatically.
fn automatic(play: PlaySpec) -> PlaySpec {
    PlaySpec { automatic: true, ..play }
}

fn book(name: &str, plays: Vec<PlaySpec>) -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: name.into(),
        description: String::new(),
        category: String::new(),
        instructions: "You test the ports of a machine the person owns.".into(),
        skills: vec![],
        tools: vec![],
        preauthorized: vec![],
        model: None,
        plays,
    };
    SavePlaybookParams { playbook, replaces: None, workspace: None }
}

fn run_of(playbook: &str, play: Option<&str>) -> RunPlaybookParams {
    RunPlaybookParams {
        playbook: playbook.into(),
        play: play.map(str::to_owned),
        input: "the lab machine".into(),
        max_turns: None,
        workspace: Some(WORKSPACE),
        automatic: vec![],
    }
}

/// A run of every Play of `playbook`, with the Plays `names` names run automatically.
fn automatic_run(playbook: &str, names: &[&str]) -> RunPlaybookParams {
    let automatic = names.iter().map(|name| (*name).to_owned()).collect();
    RunPlaybookParams { automatic, ..run_of(playbook, None) }
}

async fn plays_of(client: &mut Client, name: &str) -> Vec<PlaySpec> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    let info = playbooks.into_iter().find(|info| info.playbook.name == name).unwrap();
    info.playbook.plays
}

/// Port Testing's Plays: read the ports, wait for an OK, then fuzz them.
fn port_plays() -> Vec<PlaySpec> {
    vec![model("Read ports"), wait("Wait for my OK"), model("Fuzz ports")]
}

/// Saves Port Testing with [`port_plays`].
async fn port_testing(client: &mut Client) {
    client.save_playbook(&book("Port Testing", port_plays())).await.unwrap();
}

/// Each step of a run by name, with whether it went without stopping.
fn automatic_steps(run: &synevyr_protocol::methods::RunInfo) -> Vec<(&str, StepStatus, bool)> {
    run.steps.iter().map(|step| (step.name.as_str(), step.status, step.automatic)).collect()
}

#[tokio::test]
async fn playbook_save_with_plays_lists_them_in_order_as_saved() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    port_testing(&mut client).await;
    assert_eq!(plays_of(&mut client, "Port Testing").await, port_plays());
}

#[tokio::test]
async fn playbook_save_with_an_automatic_play_lists_it_as_automatic_and_the_rest_as_not() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let plays = vec![model("Read ports"), automatic(wait("Wait for my OK"))];
    client.save_playbook(&book("Port Testing", plays.clone())).await.unwrap();
    assert_eq!(plays_of(&mut client, "Port Testing").await, plays);
}

#[tokio::test]
async fn playbook_save_with_two_plays_of_one_name_is_invalid_params_at_the_second() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let plays = vec![model("Read ports"), wait("Read ports")];
    let saved = client.save_playbook(&book("Port Testing", plays)).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/plays/1/name"));
}

#[tokio::test]
async fn playbook_save_of_a_model_play_without_instructions_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let blank = PlaySpec { instructions: " ".into(), ..model("Read ports") };
    let saved = client.save_playbook(&book("Port Testing", vec![blank])).await;
    assert_eq!(refusal(saved), at(ErrorCode::INVALID_PARAMS, "/plays/0/instructions"));
}

#[tokio::test]
async fn playbook_save_of_a_playbook_kind_play_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut save = serde_json::to_value(book("Port Testing", vec![model("Read ports")])).unwrap();
    save["plays"][0]["kind"] = "playbook".into();
    save["plays"][0]["playbook"] = "Fuzzing".into();
    let saved = client.call::<_, serde_json::Value>("playbook.save", &save).await;
    assert_eq!(refusal(saved).0, ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn playbook_run_goes_through_its_plays_in_order_and_waits_for_the_ok() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    port_testing(&mut client).await;
    let run = client.run_playbook(&run_of("Port Testing", None)).await.unwrap();
    assert_eq!((run.playbook.as_str(), run.play), ("Port Testing", None));
    let waiting = watched(&mut client, run.id).await;
    assert_eq!(waiting.summary.status, RunStatus::Waiting);
    let steps: Vec<(&str, StepKind, Option<&str>)> = waiting
        .steps
        .iter()
        .map(|step| (step.name.as_str(), step.kind, step.playbook.as_deref()))
        .collect();
    let expected = [
        ("Read ports", StepKind::Model, Some("Port Testing")),
        ("Wait for my OK", StepKind::Approval, None),
        ("Fuzz ports", StepKind::Model, Some("Port Testing")),
    ];
    assert_eq!(steps, expected);
    client.approve_run(run.id, true).await.unwrap();
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert!(done.steps.iter().all(|step| step.status == StepStatus::Done && !step.automatic));
}

#[tokio::test]
async fn playbook_run_naming_a_wait_automatic_passes_it_on_its_own_and_records_that_it_did() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    port_testing(&mut client).await;
    let started = client.run_playbook(&automatic_run("Port Testing", &["Wait for my OK"])).await;
    let done = watched(&mut client, started.unwrap().id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let expected = [
        ("Read ports", StepStatus::Done, false),
        ("Wait for my OK", StepStatus::Done, true),
        ("Fuzz ports", StepStatus::Done, false),
    ];
    assert_eq!(automatic_steps(&done), expected);
}

#[tokio::test]
async fn playbook_run_of_a_wait_saved_automatic_passes_it_without_the_run_naming_it() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    let plays = vec![model("Read ports"), automatic(wait("Wait for my OK"))];
    client.save_playbook(&book("Port Testing", plays)).await.unwrap();
    let run = client.run_playbook(&run_of("Port Testing", None)).await.unwrap();
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert!(done.steps[1].automatic, "{:?}", done.steps[1]);
}

#[tokio::test]
async fn playbook_run_with_an_automatic_play_it_lacks_is_invalid_params_at_that_name() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    port_testing(&mut client).await;
    let params = automatic_run("Port Testing", &["Read ports", "Scan"]);
    let started = client.run_playbook(&params).await;
    assert_eq!(refusal(started), at(ErrorCode::INVALID_PARAMS, "/automatic/1"));
    assert!(client.runs(None, None).await.unwrap().runs.is_empty(), "a refused run was recorded");
}

/// An automatic model Play runs a G3 call without asking, granted as automatic.
#[tokio::test]
async fn playbook_run_of_an_automatic_model_play_runs_a_g3_call_unasked_and_records_it() {
    let (_daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    let mut save = book("Math", vec![model("Work")]);
    save.playbook.tools = vec!["math.calculate".into()];
    client.save_playbook(&save).await.unwrap();
    let run = client.run_playbook(&automatic_run("Math", &["Work"])).await.unwrap();
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let calls = &done.steps[0].calls;
    let recorded: Vec<_> =
        calls.iter().map(|call| (call.status, call.grade, call.grant.clone())).collect();
    assert_eq!(recorded, [(CallStatus::Done, Grade::G3, Some(CallGrant::Automatic))]);
    assert!(done.steps[0].automatic);
}

#[tokio::test]
async fn run_cancel_of_a_run_whose_every_play_is_automatic_still_stops_it() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Hold(vec!["half".into()])).await;
    port_testing(&mut client).await;
    let every = ["Read ports", "Wait for my OK", "Fuzz ports"];
    let run = client.run_playbook(&automatic_run("Port Testing", &every)).await.unwrap();
    assert_eq!(client.cancel_run(run.id).await.unwrap().status, RunStatus::Cancelled);
    let stopped = client.run(run.id).await.unwrap();
    assert_eq!(stopped.summary.status, RunStatus::Cancelled);
}

#[tokio::test]
async fn playbook_run_of_one_play_runs_only_that_play() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    port_testing(&mut client).await;
    let run = client.run_playbook(&run_of("Port Testing", Some("Fuzz ports"))).await.unwrap();
    assert_eq!((run.play.as_deref(), run.steps_total), (Some("Fuzz ports"), 1));
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(done.steps[0].name, "Fuzz ports");
}

#[tokio::test]
async fn playbook_run_of_a_play_it_lacks_is_invalid_params_at_play() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    port_testing(&mut client).await;
    let started = client.run_playbook(&run_of("Port Testing", Some("Scan"))).await;
    assert_eq!(refusal(started), at(ErrorCode::INVALID_PARAMS, "/play"));
}

#[tokio::test]
async fn playbook_run_of_a_playbook_without_plays_is_invalid_params_at_playbook() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    client.save_playbook(&book("Empty", vec![])).await.unwrap();
    let started = client.run_playbook(&run_of("Empty", None)).await;
    assert_eq!(refusal(started), at(ErrorCode::INVALID_PARAMS, "/playbook"));
}

#[tokio::test]
async fn playbook_run_of_an_unsaved_playbook_is_playbook_not_found() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["found".into()])).await;
    let started = client.run_playbook(&run_of("Nowhere", None)).await;
    assert_eq!(refusal(started), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook"));
}
