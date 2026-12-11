use synevyr_protocol::methods::{MadeIn, PlaybookInfo, RunStatus, SkillSpec, StepKind, StepStatus};

use super::Deleted;
use crate::fixtures::spec;
use crate::state::{RunSetup, Store};

async fn saved(store: &Store) -> PlaybookInfo {
    let plays = [("Draft", StepKind::Model), ("Check", StepKind::Approval)];
    store.save_playbook(spec("w", &plays), None).await.unwrap()
}

/// Starts a run of `w` in `workspace` and ends it with `status`, or leaves it going when
/// `status` is `None`.
async fn run_in(store: &Store, workspace: Option<u64>, status: Option<RunStatus>) -> u64 {
    let setup = RunSetup { max_turns: None, workspace };
    let (run, _) = store.start_with("w", "app", "x", setup).await.unwrap();
    if let Some(status) = status {
        store.finish_run(run.id, status, None).await.unwrap();
    }
    run.id
}

fn skill(name: &str) -> SkillSpec {
    SkillSpec {
        name: name.into(),
        description: format!("{name} things"),
        category: "Testing".into(),
        text: format!("Know {name}."),
    }
}

#[tokio::test]
async fn delete_run_finished_removes_it_and_its_steps() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let run = run_in(&store, None, Some(RunStatus::Succeeded)).await;
    assert_eq!(store.delete_run(run).await.unwrap(), Deleted::Gone);
    assert_eq!(store.run_info(run).await.unwrap(), None);
    assert_eq!(store.runs(None, None).await.unwrap(), []);
}

#[tokio::test]
async fn delete_run_missing_reports_not_found() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.delete_run(9).await.unwrap(), Deleted::NotFound);
}

#[tokio::test]
async fn delete_run_going_or_waiting_keeps_it() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let going = run_in(&store, None, None).await;
    let waiting = run_in(&store, None, None).await;
    store.begin_step(waiting, 1, StepStatus::Waiting).await.unwrap();
    for run in [going, waiting] {
        assert_eq!(store.delete_run(run).await.unwrap(), Deleted::StillGoing);
        assert!(store.run_info(run).await.unwrap().is_some());
    }
}

/// A skill a model made in a run stays when the run's record goes.
#[tokio::test]
async fn delete_run_that_made_a_skill_keeps_the_skill() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let run = run_in(&store, None, Some(RunStatus::Succeeded)).await;
    store.create_skill(skill("ports"), MadeIn::Run(run)).await.unwrap().unwrap();
    assert_eq!(store.delete_run(run).await.unwrap(), Deleted::Gone);
    assert!(store.skills().await.unwrap().iter().any(|info| info.skill.name == "ports"));
}

#[tokio::test]
async fn clear_runs_removes_the_workspaces_finished_runs_only() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let site = store.create_workspace("Site", "").await.unwrap().unwrap().id;
    let other = store.create_workspace("Other", "").await.unwrap().unwrap().id;
    let failed = run_in(&store, Some(site), Some(RunStatus::Failed)).await;
    let going = run_in(&store, Some(site), None).await;
    let elsewhere = run_in(&store, Some(other), Some(RunStatus::Succeeded)).await;
    store.clear_runs(site).await.unwrap();
    assert_eq!(store.run_info(failed).await.unwrap(), None);
    let left: Vec<u64> = store.runs(None, None).await.unwrap().iter().map(|r| r.id).collect();
    assert_eq!(left, [elsewhere, going]);
}

#[tokio::test]
async fn runs_of_one_workspace_leave_out_the_others() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let site = store.create_workspace("Site", "").await.unwrap().unwrap().id;
    let other = store.create_workspace("Other", "").await.unwrap().unwrap().id;
    let mine = run_in(&store, Some(site), Some(RunStatus::Succeeded)).await;
    run_in(&store, Some(other), None).await;
    let listed: Vec<u64> =
        store.runs(None, Some(site)).await.unwrap().iter().map(|r| r.id).collect();
    assert_eq!(listed, [mine]);
}

/// Removing a workspace takes its finished runs with it, and a run still going keeps going
/// with no workspace.
#[tokio::test]
async fn remove_workspace_deletes_its_finished_runs() {
    let store = Store::in_memory().unwrap();
    saved(&store).await;
    let site = store.create_workspace("Site", "").await.unwrap().unwrap().id;
    let done = run_in(&store, Some(site), Some(RunStatus::Succeeded)).await;
    let going = run_in(&store, Some(site), None).await;
    assert!(store.remove_workspace(site).await.unwrap());
    assert_eq!(store.run_info(done).await.unwrap(), None);
    assert!(store.run_info(going).await.unwrap().is_some());
}

/// Opening the store deletes every run with no workspace, finished or left waiting, since no
/// list shows one, and keeps a workspace's runs.
#[tokio::test]
async fn reopening_the_store_deletes_runs_with_no_workspace() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite");
    let (finished, waiting, kept) = {
        let store = Store::open(&path).unwrap();
        saved(&store).await;
        let site = store.create_workspace("Site", "").await.unwrap().unwrap().id;
        let finished = run_in(&store, None, Some(RunStatus::Succeeded)).await;
        let waiting = run_in(&store, None, None).await;
        store.begin_step(waiting, 1, StepStatus::Waiting).await.unwrap();
        let kept = run_in(&store, Some(site), Some(RunStatus::Succeeded)).await;
        (finished, waiting, kept)
    };
    let store = Store::open(&path).unwrap();
    assert_eq!(store.run_info(finished).await.unwrap(), None);
    assert_eq!(store.run_info(waiting).await.unwrap(), None);
    assert!(store.run_info(kept).await.unwrap().is_some());
}
