use synevyr_protocol::methods::{RunStatus, StepKind, StepStatus, WorkflowInfo};

use super::{INTERRUPTED, StepResult};
use crate::state::Store;
use crate::state::workflows::tests::spec;

async fn saved(store: &Store) -> WorkflowInfo {
    let steps =
        [("Draft", StepKind::Model), ("Check", StepKind::Approval), ("Send", StepKind::Model)];
    store.save_workflow(spec("w", &steps)).await.unwrap()
}

fn done(output: &str) -> StepResult {
    StepResult {
        status: StepStatus::Done,
        provider: Some("p".into()),
        model: Some("m".into()),
        output: output.into(),
        error: None,
    }
}

#[tokio::test]
async fn start_run_records_every_step_pending_and_the_controller() {
    let store = Store::in_memory().unwrap();
    let run = store.start_run(&saved(&store).await, "my-agent/1.0", "the input").await.unwrap();
    assert_eq!((run.status, run.steps_done, run.steps_total), (RunStatus::Running, 0, 3));
    assert_eq!(run.controller, "my-agent/1.0");
    let info = store.run_info(run.id).await.unwrap().unwrap();
    assert_eq!(info.input, "the input");
    assert!(info.steps.iter().all(|s| s.status == StepStatus::Pending));
    assert_eq!(info.steps[0].requested_model.as_deref(), Some("p/m"));
}

#[tokio::test]
async fn begin_step_waiting_puts_the_run_in_waiting_and_end_step_resumes_it() {
    let store = Store::in_memory().unwrap();
    let run = store.start_run(&saved(&store).await, "app", "x").await.unwrap();
    store.begin_step(run.id, 1, StepStatus::Waiting).await.unwrap();
    let waiting = store.run_info(run.id).await.unwrap().unwrap();
    assert_eq!(
        (waiting.summary.status, waiting.steps[1].status),
        (RunStatus::Waiting, StepStatus::Waiting)
    );
    store.end_step(run.id, 1, done("approved")).await.unwrap();
    let resumed = store.run_info(run.id).await.unwrap().unwrap();
    assert_eq!((resumed.summary.status, resumed.summary.steps_done), (RunStatus::Running, 1));
    assert_eq!(resumed.steps[1].output, "approved");
}

#[tokio::test]
async fn end_step_failed_leaves_a_waiting_run_waiting_until_it_is_finished() {
    let store = Store::in_memory().unwrap();
    let run = store.start_run(&saved(&store).await, "app", "x").await.unwrap();
    store.begin_step(run.id, 1, StepStatus::Waiting).await.unwrap();
    let rejected =
        StepResult { status: StepStatus::Failed, error: Some("Rejected.".into()), ..done("") };
    store.end_step(run.id, 1, rejected).await.unwrap();
    let info = store.run_info(run.id).await.unwrap().unwrap();
    assert_eq!(info.summary.status, RunStatus::Waiting);
}

#[tokio::test]
async fn finish_run_fails_the_open_step_and_skips_the_rest() {
    let store = Store::in_memory().unwrap();
    let run = store.start_run(&saved(&store).await, "app", "x").await.unwrap();
    store.begin_step(run.id, 0, StepStatus::Running).await.unwrap();
    store.finish_run(run.id, RunStatus::Cancelled, Some("Stopped.".into())).await.unwrap();
    let info = store.run_info(run.id).await.unwrap().unwrap();
    let statuses: Vec<StepStatus> = info.steps.iter().map(|s| s.status).collect();
    assert_eq!(statuses, [StepStatus::Failed, StepStatus::Skipped, StepStatus::Skipped]);
    assert_eq!(info.summary.status, RunStatus::Cancelled);
    assert!(info.summary.finished_at.is_some());
}

#[tokio::test]
async fn runs_lists_newest_first_and_filters_by_workflow() {
    let store = Store::in_memory().unwrap();
    let first = saved(&store).await;
    let other = store.save_workflow(spec("other", &[("s", StepKind::Model)])).await.unwrap();
    let a = store.start_run(&first, "app", "1").await.unwrap();
    let b = store.start_run(&other, "app", "2").await.unwrap();
    let ids: Vec<u64> = store.runs(None).await.unwrap().iter().map(|r| r.id).collect();
    assert_eq!(ids, [b.id, a.id]);
    assert_eq!(store.runs(Some("w".into())).await.unwrap(), [a]);
}

#[tokio::test]
async fn run_info_for_an_unknown_run_is_none() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.run_info(42).await.unwrap(), None);
}

#[tokio::test]
async fn reopening_the_store_fails_runs_a_stopped_daemon_left_going() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite");
    let id = {
        let store = Store::open(&path).unwrap();
        let run = store.start_run(&saved(&store).await, "app", "x").await.unwrap();
        store.begin_step(run.id, 0, StepStatus::Running).await.unwrap();
        run.id
    };
    let info = Store::open(&path).unwrap().run_info(id).await.unwrap().unwrap();
    assert_eq!(
        (info.summary.status, info.summary.error.as_deref()),
        (RunStatus::Failed, Some(INTERRUPTED))
    );
    assert_eq!(info.steps[0].status, StepStatus::Failed);
}
