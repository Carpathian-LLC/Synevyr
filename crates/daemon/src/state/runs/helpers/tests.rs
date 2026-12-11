use synevyr_protocol::methods::{RunStatus, StepKind, StepStatus};

use super::HelperRun;
use crate::fixtures::spec;
use crate::state::{INTERRUPTED, RunSetup, StepSpec, Store};

/// A store with playbook `w` and a run of it in workspace `None`, and that run's number.
async fn with_parent() -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    store.save_playbook(spec("w", &[("Draft", StepKind::Model)]), None).await.unwrap();
    let setup = RunSetup { max_turns: Some(4), workspace: None };
    let (run, _) = store.start_with("w", "app", "x", setup).await.unwrap();
    (store, run.id)
}

fn helper_of(parent: u64) -> HelperRun {
    HelperRun {
        parent,
        step: StepSpec {
            name: "Helper".into(),
            kind: StepKind::Model,
            model: None,
            instruction: "Help.".into(),
            playbook: Some("w".into()),
            automatic: true,
        },
        task: "Find the port list.".into(),
        controller: "app".into(),
        setup: RunSetup { max_turns: Some(4), workspace: None },
    }
}

#[tokio::test]
async fn start_helper_run_records_its_one_step_under_the_parents_playbook() {
    let (store, parent) = with_parent().await;
    let summary = store.start_helper_run(helper_of(parent)).await.unwrap().unwrap();
    assert_eq!((summary.playbook.as_str(), summary.play.as_deref()), ("w", Some("Helper")));
    let info = store.run_info(summary.id).await.unwrap().unwrap();
    assert_eq!(info.input, "Find the port list.");
    let step = &info.steps[0];
    assert_eq!((info.steps.len(), step.name.as_str(), step.automatic), (1, "Helper", true));
}

#[tokio::test]
async fn is_helper_holds_for_a_helper_and_not_for_the_run_that_started_it() {
    let (store, parent) = with_parent().await;
    let helper = store.start_helper_run(helper_of(parent)).await.unwrap().unwrap();
    assert!(store.is_helper(helper.id).await.unwrap());
    assert!(!store.is_helper(parent).await.unwrap());
}

#[tokio::test]
async fn start_helper_run_of_a_gone_run_records_nothing() {
    let (store, parent) = with_parent().await;
    assert_eq!(store.start_helper_run(helper_of(parent + 9)).await.unwrap(), None);
    assert_eq!(store.runs(None, None).await.unwrap().len(), 1);
}

#[tokio::test]
async fn delete_run_of_a_helpers_parent_keeps_the_helper() {
    let (store, parent) = with_parent().await;
    let helper = store.start_helper_run(helper_of(parent)).await.unwrap().unwrap();
    store.finish_run(parent, RunStatus::Succeeded, None).await.unwrap();
    store.delete_run(parent).await.unwrap();
    assert!(store.run_info(helper.id).await.unwrap().is_some());
    assert!(!store.is_helper(helper.id).await.unwrap());
}

#[tokio::test]
async fn reopening_the_store_fails_a_helper_left_waiting_since_its_parent_cant_read_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite");
    let helper = {
        let store = Store::open(&path).unwrap();
        store.save_playbook(spec("w", &[("Draft", StepKind::Model)]), None).await.unwrap();
        let site = store.create_workspace("Site", "").await.unwrap().unwrap().id;
        let setup = RunSetup { max_turns: None, workspace: Some(site) };
        let (parent, _) = store.start_with("w", "app", "x", setup).await.unwrap();
        store.begin_step(parent.id, 0, StepStatus::Running).await.unwrap();
        let mut helper = helper_of(parent.id);
        helper.setup.workspace = Some(site);
        let helper = store.start_helper_run(helper).await.unwrap().unwrap();
        store.begin_step(helper.id, 0, StepStatus::Waiting).await.unwrap();
        helper.id
    };
    let info = Store::open(&path).unwrap().run_info(helper).await.unwrap().unwrap();
    assert_eq!(
        (info.summary.status, info.summary.error.as_deref()),
        (RunStatus::Failed, Some(INTERRUPTED))
    );
}
