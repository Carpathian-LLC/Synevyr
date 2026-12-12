use serde_json::{Value, json};
use synevyr_protocol::methods::{RunStatus, StepKind};

use super::{MAX_LISTED, list};
use crate::fixtures::spec;
use crate::state::Store;

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// A store holding `count` runs of a playbook called `name`, the last one failed, and the
/// workspace they ran in.
async fn store_with_runs(name: &str, count: usize) -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    let playbook = store.save_playbook(spec(name, &[("Count", StepKind::Model)]), None).await;
    let playbook = playbook.unwrap();
    for _ in 0..count {
        let run = store.start_run(&playbook, "app", "six sevens").await.unwrap();
        let why = Some("The page didn't load.".to_owned());
        store.finish_run(run.id, RunStatus::Failed, why).await.unwrap();
    }
    let workspace = store.test_workspace().await.unwrap();
    (store, workspace)
}

#[tokio::test]
async fn list_names_each_run_of_the_workspace_newest_first_with_why_it_failed() {
    let (store, workspace) = store_with_runs("sum", 2).await;
    let listed = parsed(&list(&store, Some(workspace), &json!({})).await.unwrap());
    let runs = listed["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert!(runs[0]["run"].as_u64() > runs[1]["run"].as_u64(), "{runs:?}");
    assert_eq!(
        (&runs[0]["playbook"], &runs[0]["status"], &runs[0]["error"]),
        (&json!("sum"), &json!("failed"), &json!("The page didn't load."))
    );
    assert_eq!(listed["truncated"], json!(false));
}

#[tokio::test]
async fn list_leaves_out_other_playbooks_and_other_workspaces() {
    let (store, workspace) = store_with_runs("sum", 1).await;
    let wanted = list(&store, Some(workspace), &json!({ "playbook": " other " })).await;
    assert_eq!(parsed(&wanted.unwrap())["runs"], json!([]));
    let other = store.create_workspace("Other", "").await.unwrap().unwrap();
    let elsewhere = list(&store, Some(other.id), &json!({})).await.unwrap();
    assert_eq!(parsed(&elsewhere)["runs"], json!([]));
}

#[tokio::test]
async fn list_past_the_most_listed_cuts_the_list_and_says_so() {
    let (store, workspace) = store_with_runs("sum", MAX_LISTED + 1).await;
    let listed = parsed(&list(&store, Some(workspace), &json!({})).await.unwrap());
    assert_eq!(listed["runs"].as_array().unwrap().len(), MAX_LISTED);
    assert_eq!(listed["truncated"], json!(true));
}

#[tokio::test]
async fn list_without_a_workspace_or_with_another_argument_is_refused() {
    let (store, workspace) = store_with_runs("sum", 1).await;
    let why = list(&store, None, &json!({})).await.unwrap_err();
    assert!(why.contains("no workspace"), "{why}");
    let why = list(&store, Some(workspace), &json!({ "status": "failed" })).await.unwrap_err();
    assert!(why.starts_with("The arguments don't fit runs_list's schema"), "{why}");
}
