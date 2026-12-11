use std::path::Path;

use synevyr_protocol::methods::{
    PlaybookInfo, RunInfo, RunPlaybookParams, RunStatus, RunSummary, StepKind, StepStatus,
};

use super::rows::RunOf;
use super::{INTERRUPTED, RUN_LIST_LIMIT, RunPlan, RunSetup, StepResult, StepSpec, insert_run};
use crate::fixtures::spec;
use crate::state::{PlayStart, StateError, Store};

impl Store {
    /// Starts a run of every Play of `playbook`, which the test saved, with `setup`, and
    /// returns it with its steps. It panics when the run doesn't start.
    pub(crate) async fn start_with(
        &self,
        playbook: &str,
        controller: &str,
        input: &str,
        setup: RunSetup,
    ) -> Result<(RunSummary, Vec<StepSpec>), StateError> {
        let params = RunPlaybookParams {
            playbook: playbook.into(),
            play: None,
            input: input.into(),
            max_turns: setup.max_turns,
            workspace: setup.workspace,
            automatic: Vec::new(),
        };
        match self.start_playbook_run(&params, controller, setup).await? {
            PlayStart::Started(run, steps) => Ok((*run, steps)),
            refused @ (PlayStart::NoPlaybook
            | PlayStart::NoPlay
            | PlayStart::NoPlays
            | PlayStart::NoAutomatic(_)) => {
                panic!("a fixture's run of {playbook} didn't start: {refused:?}")
            }
        }
    }

    /// Starts a run of every Play of `playbook`, which the test saved, in the workspace
    /// [`Store::test_workspace`] gives, and returns it.
    pub(crate) async fn start_run(
        &self,
        playbook: &PlaybookInfo,
        controller: &str,
        input: &str,
    ) -> Result<RunSummary, StateError> {
        let name = &playbook.playbook.name;
        let setup = RunSetup { workspace: Some(self.test_workspace().await?), max_turns: None };
        Ok(self.start_with(name, controller, input, setup).await?.0)
    }

    /// The id of the workspace named "Tests", made the first time it's asked for, since a run
    /// with no workspace is deleted when the store opens.
    pub(crate) async fn test_workspace(&self) -> Result<u64, StateError> {
        if let Some(made) = self.create_workspace("Tests", "").await? {
            return Ok(made.id);
        }
        let all = self.workspaces().await?.workspaces;
        Ok(all.into_iter().find(|row| row.name == "Tests").map(|row| row.id).unwrap())
    }

    /// Records a run of `playbook` with no steps, like one a workflow saved without steps
    /// left before migration 29 folded it into a playbook, and returns its number.
    pub(crate) async fn run_without_steps(&self, playbook: &str) -> Result<u64, StateError> {
        let name = playbook.to_owned();
        self.run(move |connection| {
            let what = RunOf { name: &name, play: None, workflow: None, steps: &[] };
            insert_run(connection, &what, "app", "", RunSetup::default()).map(|run| run.id)
        })
        .await
    }
}

async fn saved(store: &Store) -> PlaybookInfo {
    let plays =
        [("Draft", StepKind::Model), ("Check", StepKind::Approval), ("Send", StepKind::Model)];
    store.save_playbook(spec("w", &plays), None).await.unwrap()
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

/// A run of `playbook` whose Draft step wrote "draft" and whose Check step waits on it.
async fn waiting_at_check(store: &Store, playbook: &PlaybookInfo) -> u64 {
    let run = store.start_run(playbook, "app", "the brief").await.unwrap();
    store.begin_step(run.id, 0, StepStatus::Running).await.unwrap();
    store.end_step(run.id, 0, done("draft")).await.unwrap();
    store.begin_step(run.id, 1, StepStatus::Waiting).await.unwrap();
    run.id
}

/// Run `id` as a store opened afresh on `path` finds it.
async fn reopened(path: &Path, id: u64) -> RunInfo {
    Store::open(path).unwrap().run_info(id).await.unwrap().unwrap()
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
    assert_eq!((info.steps[0].name.as_str(), info.summary.playbook.as_str()), ("Draft", "w"));
}

#[tokio::test]
async fn start_run_returns_the_steps_the_run_was_recorded_with() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let (run, steps) = store.start_with("w", "app", "x", RunSetup::default()).await.unwrap();
    let names: Vec<&str> = steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(names, ["Draft", "Check", "Send"]);
    assert_eq!(store.waiting_runs().await.unwrap(), []);
    assert_eq!(run.steps_total, 3);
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
async fn runs_lists_newest_first_and_filters_by_playbook() {
    let store = Store::in_memory().unwrap();
    let first = saved(&store).await;
    let other = store.save_playbook(spec("other", &[("s", StepKind::Model)]), None).await.unwrap();
    let a = store.start_run(&first, "app", "1").await.unwrap();
    let b = store.start_run(&other, "app", "2").await.unwrap();
    let ids: Vec<u64> = store.runs(None, None).await.unwrap().iter().map(|r| r.id).collect();
    assert_eq!(ids, [b.id, a.id]);
    assert_eq!(store.runs(Some("w".into()), None).await.unwrap(), [a]);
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
    let info = reopened(&path, id).await;
    assert_eq!(
        (info.summary.status, info.summary.error.as_deref()),
        (RunStatus::Failed, Some(INTERRUPTED))
    );
    assert_eq!(info.steps[0].status, StepStatus::Failed);
}

#[tokio::test]
async fn reopening_the_store_keeps_a_run_waiting_for_approval_waiting() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite");
    let id = {
        let store = Store::open(&path).unwrap();
        waiting_at_check(&store, &saved(&store).await).await
    };
    let info = reopened(&path, id).await;
    assert_eq!((info.summary.status, info.summary.error), (RunStatus::Waiting, None));
    assert_eq!(info.steps[1].status, StepStatus::Waiting);
}

/// A rejection is saved, then the run is ended. A daemon that stopped between the two left
/// a waiting run that nothing waits in, which no decision could ever end.
#[tokio::test]
async fn reopening_the_store_fails_a_waiting_run_whose_approval_was_already_rejected() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite");
    let id = {
        let store = Store::open(&path).unwrap();
        let id = waiting_at_check(&store, &saved(&store).await).await;
        let rejected =
            StepResult { status: StepStatus::Failed, error: Some("Rejected.".into()), ..done("") };
        store.end_step(id, 1, rejected).await.unwrap();
        id
    };
    let info = reopened(&path, id).await;
    assert_eq!(
        (info.summary.status, info.summary.error.as_deref()),
        (RunStatus::Failed, Some(INTERRUPTED))
    );
}

#[tokio::test]
async fn waiting_runs_carry_each_steps_instruction_and_the_text_the_approval_waits_on() {
    let store = Store::in_memory().unwrap();
    let playbook = saved(&store).await;
    let id = waiting_at_check(&store, &playbook).await;
    let (_, steps) = store.start_with("w", "app", "x", RunSetup::default()).await.unwrap();
    let plan = RunPlan {
        id,
        controller: "app".into(),
        steps,
        from: 1,
        input: "draft".into(),
        setup: RunSetup { workspace: Some(store.test_workspace().await.unwrap()), max_turns: None },
    };
    assert_eq!(store.waiting_runs().await.unwrap(), [plan]);
}

/// A run that works toward goals picks back up after a restart with the same turn limit and
/// the same workspace.
#[tokio::test]
async fn waiting_runs_keep_the_turns_each_model_step_may_take_and_the_workspace() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let site = store.create_workspace("Site", "").await.unwrap().unwrap();
    let setup = RunSetup { max_turns: Some(8), workspace: Some(site.id) };
    let (run, _) = store.start_with("w", "app", "x", setup).await.unwrap();
    store.begin_step(run.id, 1, StepStatus::Waiting).await.unwrap();
    let plans = store.waiting_runs().await.unwrap();
    assert_eq!(plans.iter().map(|plan| plan.setup).collect::<Vec<_>>(), [setup]);
}

/// Removing a workspace leaves a run that worked in it with none, rather than refusing.
#[tokio::test]
async fn waiting_run_whose_workspace_was_removed_has_none() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let site = store.create_workspace("Site", "").await.unwrap().unwrap();
    let setup = RunSetup { max_turns: None, workspace: Some(site.id) };
    let (run, _) = store.start_with("w", "app", "x", setup).await.unwrap();
    store.begin_step(run.id, 1, StepStatus::Waiting).await.unwrap();
    assert!(store.remove_workspace(site.id).await.unwrap());
    let plans = store.waiting_runs().await.unwrap();
    assert_eq!(plans.iter().map(|plan| plan.setup).collect::<Vec<_>>(), [RunSetup::default()]);
}

#[tokio::test]
async fn waiting_runs_with_the_approval_first_wait_on_the_runs_input() {
    let store = Store::in_memory().unwrap();
    let first = spec("first", &[("Check", StepKind::Approval)]);
    let playbook = store.save_playbook(first, None).await.unwrap();
    let run = store.start_run(&playbook, "app", "the brief").await.unwrap();
    store.begin_step(run.id, 0, StepStatus::Waiting).await.unwrap();
    let plans = store.waiting_runs().await.unwrap();
    let starts: Vec<(usize, &str)> = plans.iter().map(|p| (p.from, p.input.as_str())).collect();
    assert_eq!(starts, [(0, "the brief")]);
}

#[tokio::test]
async fn runs_keeps_a_waiting_run_older_than_the_newest_it_lists() {
    let store = Store::in_memory().unwrap();
    let playbook = saved(&store).await;
    let old = waiting_at_check(&store, &playbook).await;
    for _ in 0..RUN_LIST_LIMIT {
        store.start_run(&playbook, "app", "newer").await.unwrap();
    }
    let listed = store.runs(None, None).await.unwrap();
    assert_eq!(listed.len(), usize::try_from(RUN_LIST_LIMIT).unwrap() + 1);
    assert_eq!(listed.last().map(|run| run.id), Some(old));
}

#[tokio::test]
async fn runs_of_one_playbook_leave_out_another_playbooks_waiting_run() {
    let store = Store::in_memory().unwrap();
    waiting_at_check(&store, &saved(&store).await).await;
    let other = store.save_playbook(spec("other", &[("s", StepKind::Model)]), None).await.unwrap();
    let mine = store.start_run(&other, "app", "x").await.unwrap();
    assert_eq!(store.runs(Some("other".into()), None).await.unwrap(), [mine]);
}
