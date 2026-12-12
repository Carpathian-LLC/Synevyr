use synevyr_protocol::methods::{
    Role, RunInfo, RunStatus, RunStepInfo, RunSummary, StepKind, StepStatus,
};

use super::{Active, Engine, conversation, handed, with_partial};
use crate::fixtures::shared_in;
use crate::fixtures::spec;
use crate::state::{StepResult, StepSpec, Store};

/// How many runs meet the daemon's stop with a decision already sent. A stop that lost to the
/// decision even now and then would let one of them through.
const DECIDED_AS_IT_STOPS: usize = 32;

fn run(id: u64, statuses: &[StepStatus]) -> RunInfo {
    let summary = RunSummary {
        id,
        playbook: "w".into(),
        workflow: None,
        play: None,
        controller: "app".into(),
        status: RunStatus::Running,
        steps_done: 0,
        steps_total: 2,
        error: None,
        started_at: 0,
        finished_at: None,
    };
    let steps = statuses
        .iter()
        .map(|status| RunStepInfo {
            name: "s".into(),
            kind: StepKind::Model,
            requested_model: None,
            status: *status,
            provider: None,
            model: None,
            output: String::new(),
            error: None,
            started_at: None,
            finished_at: None,
            calls: Vec::new(),
            playbook: None,
            goal_check: None,
            automatic: false,
            run: None,
            workflow_box: None,
        })
        .collect();
    RunInfo { summary, input: "in".into(), steps }
}

/// An engine driving run `id`, whose running step has streamed `partial`.
pub(super) fn engine_with(id: u64, partial: Option<(usize, &str)>) -> Engine {
    let engine = Engine::default();
    let active = Active {
        cancel: tokio_util::sync::CancellationToken::new(),
        approval: None,
        partial: partial.map(|(position, text)| (position, text.to_owned())),
        steering: super::steering::Steering::default(),
    };
    engine.lock().insert(id, active);
    engine
}

#[test]
fn conversation_sends_the_instruction_as_system_then_the_input() {
    let messages = conversation("  Summarize.  ", "the text");
    let roles: Vec<Role> = messages.iter().map(|m| m.role).collect();
    assert_eq!(roles, [Role::System, Role::User]);
    assert_eq!(
        (messages[0].content.as_str(), messages[1].content.as_str()),
        ("Summarize.", "the text")
    );
}

#[test]
fn conversation_without_an_instruction_is_only_the_input() {
    let messages = conversation("   ", "the text");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].role, Role::User);
}

fn model_step(name: &str) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind: StepKind::Model,
        model: None,
        instruction: String::new(),
        playbook: None,
        automatic: false,
    }
}

#[test]
fn handed_tells_a_later_step_its_place_the_task_and_what_came_before() {
    let steps = [model_step("Recon"), model_step("Report")];
    let work = handed(&steps, 1, "Check example.com", "Found three hosts.");
    assert!(work.starts_with("This is step 2 of 2 in this run: Report."), "{work}");
    assert!(work.contains("The run's task:\nCheck example.com"), "{work}");
    assert!(work.ends_with("What the step before handed on:\nFound three hosts."), "{work}");
}

#[test]
fn handed_gives_the_first_step_the_task_once() {
    let steps = [model_step("Recon"), model_step("Report")];
    let work = handed(&steps, 0, "Check example.com", "Check example.com");
    assert!(work.starts_with("This is step 1 of 2 in this run: Recon."), "{work}");
    assert_eq!(work.matches("Check example.com").count(), 1, "{work}");
}

#[test]
fn handed_leaves_a_run_of_one_step_with_its_input() {
    let work = handed(&[model_step("Only")], 0, "the task", "the task");
    assert_eq!(work, "the task");
}

#[test]
fn with_partial_fills_the_running_step_with_what_streamed_so_far() {
    let partial = Some((1, "half an ans".to_owned()));
    let info = with_partial(run(1, &[StepStatus::Done, StepStatus::Running]), partial);
    assert_eq!(info.steps[1].output, "half an ans");
}

#[test]
fn with_partial_leaves_a_step_that_already_finished_alone() {
    let partial = Some((0, "stale".to_owned()));
    let info = with_partial(run(1, &[StepStatus::Done, StepStatus::Running]), partial);
    assert_eq!(info.steps[0].output, "");
}

/// A model step saves its result, then clears what it streamed. A read of the store from just
/// before the save must not meet the partial from just after the clear.
#[test]
fn load_run_as_its_step_ends_still_shows_what_the_step_streamed() {
    // One blocking thread runs store calls in the order they are made.
    let runtime =
        tokio::runtime::Builder::new_current_thread().max_blocking_threads(1).build().unwrap();
    runtime.block_on(async {
        let store = Store::in_memory().unwrap();
        let playbook = store.save_playbook(spec("w", &[("Draft", StepKind::Model)]), None).await;
        let id = store.start_run(&playbook.unwrap(), "app", "in").await.unwrap().id;
        store.begin_step(id, 0, StepStatus::Running).await.unwrap();
        let engine = engine_with(id, Some((0, "half")));
        let load = engine.load_run(&store, id);
        tokio::pin!(load);
        tokio::select! {
            biased;
            _ = &mut load => panic!("the store answered without a blocking thread"),
            () = std::future::ready(()) => {}
        }
        let done = StepResult {
            status: StepStatus::Done,
            provider: None,
            model: None,
            output: "whole".into(),
            error: None,
        };
        store.end_step(id, 0, done).await.unwrap();
        if let Some(active) = engine.lock().get_mut(&id) {
            active.partial = None;
        }
        let info = load.await.unwrap().unwrap();
        assert_eq!(
            (info.steps[0].status, info.steps[0].output.as_str()),
            (StepStatus::Running, "half")
        );
    });
}

#[test]
fn decide_without_a_waiting_step_returns_none() {
    let engine = engine_with(1, None);
    assert_eq!(engine.decide(1, true), None);
    assert_eq!(engine.decide(2, true), None);
}

#[test]
fn decide_returns_the_position_of_the_step_it_decided_once() {
    let engine = engine_with(1, None);
    let (sender, decision) = tokio::sync::oneshot::channel();
    if let Some(run) = engine.lock().get_mut(&1) {
        run.approval = Some((2, sender));
    }
    assert_eq!(engine.decide(1, false), Some(2));
    assert_eq!(decision.blocking_recv(), Ok(false));
    assert_eq!(engine.decide(1, true), None);
}

/// The daemon's stop cancels the `run.approve` call that sent a decision, so that call never
/// says the decision took. The run must then still be waiting for it at the next start.
#[test]
fn approval_decided_as_the_daemon_stops_stays_waiting_for_the_next_start() {
    // On one thread no run is driven until the test waits on them, so each run finds its
    // decision and the stop both ready.
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let folder = tempfile::tempdir().unwrap();
        let shared = shared_in(folder.path()).unwrap();
        let plays = spec("w", &[("Check", StepKind::Approval), ("Send", StepKind::Model)]);
        let playbook = shared.store.save_playbook(plays, None).await.unwrap();
        let mut ids = Vec::new();
        for _ in 0..DECIDED_AS_IT_STOPS {
            let id = shared.store.start_run(&playbook, "app", "in").await.unwrap().id;
            shared.store.begin_step(id, 0, StepStatus::Waiting).await.unwrap();
            ids.push(id);
        }
        super::resume(&shared).await.unwrap();
        for id in ids {
            assert_eq!(shared.engine.decide(id, true), Some(0));
        }
        shared.stopping.cancel();
        shared.background.close();
        shared.background.wait().await;
        let waiting = shared.store.waiting_runs().await.unwrap();
        let at: Vec<usize> = waiting.iter().map(|plan| plan.from).collect();
        assert_eq!(at, vec![0; DECIDED_AS_IT_STOPS]);
    });
}

#[test]
fn cancel_reports_whether_the_run_is_being_driven() {
    let engine = engine_with(1, None);
    assert!(engine.cancel(1));
    assert!(!engine.cancel(2));
}
