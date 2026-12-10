use synevyr_protocol::methods::{
    HookAction, HookEvent, HookSpec, HookStart, RunStatus, StepKind, StepStatus,
};

use super::HookSave;
use crate::state::workflows::tests::spec;
use crate::state::{StepResult, Store};

/// A store holding the workflows Draft and Publish, each one model step.
async fn store_with_two() -> Store {
    let store = Store::in_memory().unwrap();
    for name in ["Draft", "Publish"] {
        store.save_workflow(spec(name, &[("Write", StepKind::Model)])).await.unwrap();
    }
    store
}

fn runs_publish(event: HookEvent) -> HookSpec {
    HookSpec {
        workflow: "Draft".into(),
        event,
        action: HookAction::Run,
        starts: Some("Publish".into()),
    }
}

async fn saved(store: &Store, hook: HookSpec) -> u64 {
    match store.save_hook(hook, None).await.unwrap() {
        HookSave::Saved(info) => info.id,
        refused @ (HookSave::NoWorkflow(_) | HookSave::NotFound) => {
            panic!("the hook was refused: {refused:?}")
        }
    }
}

async fn finished_with(store: &Store, workflow: &str, output: &str) -> u64 {
    let (run, _) = store.start_run_of(workflow, "cli", "the input", None).await.unwrap().unwrap();
    let result = StepResult {
        status: StepStatus::Done,
        provider: None,
        model: None,
        output: output.into(),
        error: None,
    };
    store.end_step(run.id, 0, result).await.unwrap();
    store.finish_run(run.id, RunStatus::Succeeded, None).await.unwrap();
    run.id
}

#[tokio::test]
async fn save_hook_naming_a_workflow_no_one_saved_is_refused() {
    let store = store_with_two().await;
    let mut hook = runs_publish(HookEvent::Finished);
    hook.starts = Some("Nowhere".into());
    let refused = store.save_hook(hook, None).await.unwrap();
    assert_eq!(refused, HookSave::NoWorkflow("Nowhere".into()));
    assert_eq!(store.hooks(None).await.unwrap().unwrap(), vec![]);
}

#[tokio::test]
async fn save_hook_over_an_id_no_hook_has_is_not_found() {
    let store = store_with_two().await;
    let refused = store.save_hook(runs_publish(HookEvent::Finished), Some(99)).await.unwrap();
    assert_eq!(refused, HookSave::NotFound);
}

#[tokio::test]
async fn save_hook_over_its_id_edits_it_in_place() {
    let store = store_with_two().await;
    let id = saved(&store, runs_publish(HookEvent::Finished)).await;
    let failed = runs_publish(HookEvent::Failed);
    let notify = HookSpec { action: HookAction::Notify, starts: None, ..failed };
    let HookSave::Saved(edited) = store.save_hook(notify.clone(), Some(id)).await.unwrap() else {
        panic!("the edit was refused");
    };
    assert_eq!((edited.id, edited.hook), (id, notify));
    assert_eq!(store.hooks(Some("Draft".into())).await.unwrap().unwrap().len(), 1);
}

#[tokio::test]
async fn hooks_follow_a_rename_of_either_workflow_and_go_with_its_deletion() {
    let store = store_with_two().await;
    let id = saved(&store, runs_publish(HookEvent::Finished)).await;
    let renamed = spec("Release", &[("Write", StepKind::Model)]);
    store.save_workflow_over(renamed, Some("Publish".into())).await.unwrap();
    let listed = store.hooks(Some("Draft".into())).await.unwrap().unwrap();
    assert_eq!(listed.first().and_then(|hook| hook.hook.starts.as_deref()), Some("Release"));
    store.remove_workflow("Release").await.unwrap();
    assert_eq!(store.hooks(None).await.unwrap().unwrap(), vec![]);
    assert!(!store.remove_hook(id).await.unwrap());
}

#[tokio::test]
async fn hooks_of_a_workflow_no_one_saved_is_none() {
    let store = store_with_two().await;
    assert_eq!(store.hooks(Some("Nowhere".into())).await.unwrap(), None);
}

#[tokio::test]
async fn firing_hands_on_the_last_output_and_only_the_events_hooks() {
    let store = store_with_two().await;
    let id = saved(&store, runs_publish(HookEvent::Finished)).await;
    saved(&store, runs_publish(HookEvent::Failed)).await;
    let run = finished_with(&store, "Draft", "the draft").await;
    let firing = store.firing(run, HookEvent::Finished).await.unwrap().unwrap();
    assert_eq!(firing.hooks.iter().map(|hook| hook.id).collect::<Vec<_>>(), vec![id]);
    assert_eq!((firing.hand_on.as_str(), firing.depth), ("the draft", 0));
    assert_eq!(store.firing(run, HookEvent::Waiting).await.unwrap(), None);
}

#[tokio::test]
async fn start_hooked_run_records_its_hook_and_counts_the_depth_of_the_chain() {
    let store = store_with_two().await;
    let id = saved(&store, runs_publish(HookEvent::Finished)).await;
    let first = finished_with(&store, "Draft", "the draft").await;
    let start = HookStart { hook: id, run: first };
    let started = store.start_hooked_run(start, "Draft".into(), "the draft".into()).await;
    let (summary, plan) = started.unwrap().unwrap();
    assert_eq!(summary.started_by, Some(start));
    assert_eq!((plan.controller.as_str(), plan.input.as_str()), ("cli", "the draft"));
    let listed = store.run_info(summary.id).await.unwrap().unwrap();
    assert_eq!(listed.summary.started_by, Some(start), "the store keeps who started it");
    let firing = store.firing(summary.id, HookEvent::Finished).await.unwrap().unwrap();
    assert_eq!(firing.depth, 1);
    assert_eq!(firing.hand_on, "the draft", "a run with no output hands on its input");
}

#[tokio::test]
async fn start_hooked_run_of_a_workflow_no_one_saved_is_none() {
    let store = store_with_two().await;
    let run = finished_with(&store, "Draft", "the draft").await;
    let start = HookStart { hook: 1, run };
    let started = store.start_hooked_run(start, "Nowhere".into(), "x".into()).await.unwrap();
    assert_eq!(started, None);
}
