use synevyr_protocol::methods::{
    Role, RunInfo, RunStatus, RunStepInfo, RunSummary, StepKind, StepSpec, StepStatus, WorkflowSpec,
};

use super::{Active, Engine, conversation, with_partial};
use crate::state::{StepResult, Store};

fn run(id: u64, statuses: &[StepStatus]) -> RunInfo {
    let summary = RunSummary {
        id,
        workflow: "w".into(),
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
        })
        .collect();
    RunInfo { summary, input: "in".into(), steps }
}

fn engine_with(id: u64, partial: Option<(usize, &str)>) -> Engine {
    let engine = Engine::default();
    let active = Active {
        cancel: tokio_util::sync::CancellationToken::new(),
        approval: None,
        partial: partial.map(|(position, text)| (position, text.to_owned())),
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
        let step = StepSpec {
            name: "Draft".into(),
            kind: StepKind::Model,
            model: None,
            instruction: String::new(),
        };
        let spec = WorkflowSpec { name: "w".into(), description: String::new(), steps: vec![step] };
        let workflow = store.save_workflow(spec).await.unwrap();
        let id = store.start_run(&workflow, "app", "in").await.unwrap().id;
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

#[test]
fn cancel_reports_whether_the_run_is_being_driven() {
    let engine = engine_with(1, None);
    assert!(engine.cancel(1));
    assert!(!engine.cancel(2));
}
