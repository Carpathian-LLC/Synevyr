use synevyr_protocol::methods::{StepKind, StepStatus};

use crate::state::Store;
use crate::state::workflows::tests::spec;

/// A store with a run of one model step, started, and its number.
async fn running() -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    let workflow = store.save_workflow(spec("w", &[("Look", StepKind::Model)])).await.unwrap();
    let run = store.start_run(&workflow, "app", "the brief").await.unwrap();
    store.begin_step(run.id, 0, StepStatus::Running).await.unwrap();
    (store, run.id)
}

#[tokio::test]
async fn step_steers_reads_each_rounds_instructions_back_in_the_order_they_were_sent() {
    let (store, run) = running().await;
    store.record_steers(run, 0, 2, vec!["Check the logs.".into()]).await.unwrap();
    let both = vec!["Skip the tests.".into(), "Be brief.".into()];
    store.record_steers(run, 0, 0, both.clone()).await.unwrap();
    let steers = store.step_steers(run, 0).await.unwrap();
    assert_eq!(steers.get(&0), Some(&both));
    assert_eq!(steers.get(&2), Some(&vec!["Check the logs.".to_owned()]));
    assert_eq!(steers.len(), 2);
}

#[tokio::test]
async fn step_steers_of_a_step_that_read_none_is_empty() {
    let (store, run) = running().await;
    store.record_steers(run, 0, 0, vec!["Be brief.".into()]).await.unwrap();
    assert!(store.step_steers(run, 1).await.unwrap().is_empty());
}

#[tokio::test]
async fn record_steers_for_a_step_the_run_doesnt_have_fails() {
    let (store, run) = running().await;
    assert!(store.record_steers(run, 4, 0, vec!["Be brief.".into()]).await.is_err());
}
