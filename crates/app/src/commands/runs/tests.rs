use std::sync::mpsc::Receiver;
use std::thread::{self, JoinHandle};

use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CallGrant, GOAL_TOOL, MAX_TURNS, RunInfo, RunStatus, RunSummary, ToolCallInfo, WorkspaceInfo,
};
use synevyr_testkit::{FakeProvider, TestDaemon, WORKSPACE};
use tauri::WebviewWindow;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use super::super::tests::{
    MESSAGE_LIMIT, analyst, clock_reader_of, console_with_a_waiting_call, failure, invoke,
    save_playbook,
};

/// The console's calls into the app, which hold the turn limit its field allows and the tool it
/// reads a goal report from.
const CONSOLE_API: &str = include_str!("../../../../../console/src/api.ts");

#[test]
fn max_turns_the_console_allows_is_the_most_the_daemon_allows() {
    assert!(CONSOLE_API.contains(&format!("export const MAX_TURNS = {MAX_TURNS};")));
}

#[test]
fn goal_tool_the_console_reads_is_the_one_the_daemon_offers() {
    assert!(CONSOLE_API.contains(&format!("export const GOAL_TOOL = \"{GOAL_TOOL}\";")));
}

/// The window's channel ids for a watched run's changes and a sent instruction's queued run.
const ON_CHANGE: u32 = 11;
const ON_QUEUED: u32 = 12;

/// The request id the run page sends an instruction under.
const STEER_REQUEST: &str = "s1";

/// The instruction the tests send a run.
const STEER: &str = "Give the time in UTC.";

/// A console connected to a model that reads the clock `times` times in one reply, each read
/// waiting for a person, with the playbook `clock` saved, whose one model Play may read it.
/// Connecting makes the workspace [`WORKSPACE`].
fn clock_console(
    daemon: &TestDaemon,
    times: usize,
) -> (WebviewWindow<MockRuntime>, Receiver<(u32, Value)>, FakeProvider) {
    let fake = clock_reader_of(times);
    let (window, received) = console_with_a_waiting_call(daemon, &fake);
    let mut clock = analyst("clock", &["time.now"], &[]);
    clock["plays"] = json!([{ "name": "Read", "kind": "model", "instructions": "Read it." }]);
    save_playbook(&window, clock, None).unwrap();
    (window, received, fake)
}

/// Starts `clock` in [`WORKSPACE`] the way the Playbooks screen does, letting each model Play
/// take `max_turns`, which `null` leaves out.
fn start(window: &WebviewWindow<MockRuntime>, max_turns: &Value) -> Result<Value, Value> {
    let run = json!({
        "playbook": "clock",
        "input": "What time is it?",
        "max_turns": max_turns,
        "workspace": WORKSPACE,
    });
    invoke(window, "run_playbook", json!({ "run": run }))
}

/// The number of a run of `clock` started without a turn limit.
fn started(window: &WebviewWindow<MockRuntime>) -> u64 {
    let run: RunSummary = serde_json::from_value(start(window, &Value::Null).unwrap()).unwrap();
    run.id
}

/// Watches run `run` the way its page does, until it finishes or waits.
fn rested(window: &WebviewWindow<MockRuntime>, run: u64) -> RunInfo {
    let on_change = format!("__CHANNEL__:{ON_CHANGE}");
    let args = json!({ "request": format!("w{run}"), "run": run, "onChange": on_change });
    serde_json::from_value(invoke(window, "watch_run", args).unwrap()).unwrap()
}

/// The first step's calls.
fn calls(run: &RunInfo) -> &[ToolCallInfo] {
    &run.steps.first().unwrap().calls
}

/// Sends run `run` `instruction` from another thread, as the run page does while it goes on
/// taking clicks.
fn steering(
    window: &WebviewWindow<MockRuntime>,
    run: u64,
    instruction: &str,
) -> JoinHandle<Result<Value, Value>> {
    let window = window.clone();
    let args = json!({
        "request": STEER_REQUEST,
        "run": run,
        "instruction": instruction,
        "onQueued": format!("__CHANNEL__:{ON_QUEUED}"),
    });
    thread::spawn(move || invoke(&window, "steer_run", args))
}

/// The run the window hears once the daemon has queued the instruction.
fn queued(received: &Receiver<(u32, Value)>) -> RunInfo {
    loop {
        let (channel, message) = received.recv_timeout(MESSAGE_LIMIT).unwrap();
        if channel == ON_QUEUED {
            return serde_json::from_value(message).unwrap();
        }
    }
}

/// Whether any request the model got holds `text`.
fn model_got(fake: &FakeProvider, text: &str) -> bool {
    fake.completions().iter().any(|body| body.to_string().contains(text))
}

#[test]
fn run_playbook_with_more_turns_than_allowed_fails_on_the_max_turns_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 1);
    let refused = start(&window, &json!(MAX_TURNS + 1));
    assert_eq!(failure(refused), (ErrorCode::INVALID_PARAMS.0, Some("/max_turns".to_owned())));
}

#[test]
fn run_playbook_of_a_playbook_without_plays_fails_on_the_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 1);
    save_playbook(&window, analyst("Notes", &[], &[]), None).unwrap();
    let run = json!({ "playbook": "Notes", "input": "Tighten this.", "workspace": WORKSPACE });
    let args = json!({ "run": run });
    let refused = invoke(&window, "run_playbook", args);
    assert_eq!(failure(refused), (ErrorCode::INVALID_PARAMS.0, Some("/playbook".to_owned())));
}

#[test]
fn approve_run_standing_lets_the_runs_later_calls_of_the_tool_run_without_asking() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 2);
    let run = started(&window);
    let first = calls(&rested(&window, run)).first().unwrap().id.clone();
    let standing = json!({ "run": run, "approve": true, "standing": true });
    invoke(&window, "approve_run", standing).unwrap();
    let done = rested(&window, run);
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let grants: Vec<Option<CallGrant>> = calls(&done).iter().map(|c| c.grant.clone()).collect();
    assert_eq!(grants, [None, Some(CallGrant::Standing { call: first })]);
}

#[test]
fn steer_run_with_a_blank_instruction_fails_on_the_instruction_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 1);
    let run = started(&window);
    let refused = steering(&window, run, "  ").join().unwrap();
    assert_eq!(failure(refused), (ErrorCode::INVALID_PARAMS.0, Some("/instruction".to_owned())));
}

#[test]
fn steer_run_sends_the_queued_run_and_answers_once_the_model_reads_the_instruction() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, received, fake) = clock_console(&daemon, 1);
    let run = started(&window);
    rested(&window, run);
    let sending = steering(&window, run, STEER);
    assert_eq!(queued(&received).summary.id, run);
    invoke(&window, "approve_run", json!({ "run": run, "approve": true })).unwrap();
    let answered: RunSummary = serde_json::from_value(sending.join().unwrap().unwrap()).unwrap();
    assert_eq!(answered.id, run);
    assert_eq!(rested(&window, run).summary.status, RunStatus::Succeeded);
    assert!(model_got(&fake, STEER));
}

/// Leaving the run page cancels an instruction still waiting, and the model never reads it.
#[test]
fn cancel_while_an_instruction_waits_takes_it_back_before_the_model_reads_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, received, fake) = clock_console(&daemon, 1);
    let run = started(&window);
    rested(&window, run);
    let sending = steering(&window, run, STEER);
    queued(&received);
    invoke(&window, "cancel", json!({ "request": STEER_REQUEST })).unwrap();
    assert_eq!(failure(sending.join().unwrap()).0, ErrorCode::CANCELLED.0);
    invoke(&window, "approve_run", json!({ "run": run, "approve": true })).unwrap();
    assert_eq!(rested(&window, run).summary.status, RunStatus::Succeeded);
    assert!(!model_got(&fake, STEER));
}

#[test]
fn steer_run_on_a_finished_run_fails_with_run_finished() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 1);
    let run = started(&window);
    rested(&window, run);
    invoke(&window, "cancel_run", json!({ "run": run })).unwrap();
    let refused = steering(&window, run, STEER).join().unwrap();
    assert_eq!(failure(refused).0, ErrorCode::RUN_FINISHED.0);
}

/// The runs the Runs screen lists for `workspace`, which `null` leaves out.
fn listed(window: &WebviewWindow<MockRuntime>, workspace: &Value) -> Vec<u64> {
    let runs = invoke(window, "runs", json!({ "workspace": workspace })).unwrap();
    let runs: Vec<RunSummary> = serde_json::from_value(runs).unwrap();
    runs.iter().map(|run| run.id).collect()
}

/// Starts `clock` in workspace `workspace`, waits for it to rest, and stops it.
fn stopped_in(window: &WebviewWindow<MockRuntime>, workspace: u64) -> u64 {
    let run = json!({ "playbook": "clock", "input": "What time is it?", "workspace": workspace });
    let run: RunSummary =
        serde_json::from_value(invoke(window, "run_playbook", json!({ "run": run })).unwrap())
            .unwrap();
    rested(window, run.id);
    invoke(window, "cancel_run", json!({ "run": run.id })).unwrap();
    run.id
}

#[test]
fn delete_run_refuses_a_waiting_run_and_deletes_it_once_stopped() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 1);
    let run = started(&window);
    rested(&window, run);
    let refused = invoke(&window, "delete_run", json!({ "run": run }));
    assert_eq!(failure(refused).0, ErrorCode::RUN_STILL_GOING.0);
    invoke(&window, "cancel_run", json!({ "run": run })).unwrap();
    invoke(&window, "delete_run", json!({ "run": run })).unwrap();
    assert_eq!(listed(&window, &Value::Null), Vec::<u64>::new());
}

#[test]
fn clear_runs_deletes_the_workspaces_finished_runs_and_keeps_the_others() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _received, _fake) = clock_console(&daemon, 2);
    let named = |name: &str| -> u64 {
        let made = invoke(&window, "create_workspace", json!({ "name": name, "description": "" }));
        serde_json::from_value::<WorkspaceInfo>(made.unwrap()).unwrap().id
    };
    let (atlas, other) = (named("Atlas"), named("Other"));
    stopped_in(&window, atlas);
    let kept = stopped_in(&window, other);
    invoke(&window, "clear_runs", json!({ "workspace": atlas })).unwrap();
    assert_eq!(listed(&window, &json!(atlas)), Vec::<u64>::new());
    assert_eq!(listed(&window, &Value::Null), [kept]);
}
