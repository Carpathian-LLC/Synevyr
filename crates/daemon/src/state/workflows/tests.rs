use synevyr_protocol::methods::{
    Arrow, ArrowRule, BoxWork, StepKind, WorkflowBox, WorkflowInfo, WorkflowSpec,
};
use synevyr_testkit::workflow_of as workflow;

use super::WorkflowSave;
use crate::state::{Removal, RunSetup, StepSpec, Store};

/// A store with a workspace called Lab, and its id.
async fn lab() -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    let workspace = store.create_workspace("Lab", "").await.unwrap().unwrap().id;
    (store, workspace)
}

/// Saves `spec` in `workspace` over `replaces`, and returns what the store saved. It panics
/// when the save is refused.
async fn saved(
    store: &Store,
    workspace: u64,
    spec: WorkflowSpec,
    replaces: Option<&str>,
) -> WorkflowInfo {
    let save = store.save_workflow(workspace, spec, replaces.map(str::to_owned)).await.unwrap();
    let WorkflowSave::Saved(info) = save else { panic!("the workflow was refused: {save:?}") };
    *info
}

/// Scan, which runs Writer and then waits for an OK when Writer mentions ports, or runs
/// Researcher when a model decides the answer is about the web.
fn branching() -> WorkflowSpec {
    let wait = WorkflowBox { id: 7, work: BoxWork::Wait, x: 300, y: -20 };
    let mut spec = workflow("Scan", &["Writer", "Researcher"]);
    spec.description = "Scans and checks.".into();
    spec.boxes.push(wait);
    let mentions = ArrowRule::AnswerMentions { words: "port".into() };
    let decides = ArrowRule::ModelDecides { purpose: "It is about the web".into() };
    let exists = ArrowRule::FileExists { file: "a.md".into() };
    spec.arrows = vec![
        Arrow { from: 0, to: 7, rules: vec![mentions, ArrowRule::YouDecide] },
        Arrow { from: 0, to: 1, rules: vec![decides, exists] },
        Arrow { from: 7, to: 1, rules: vec![ArrowRule::Otherwise, ArrowRule::Always] },
        Arrow { from: 1, to: 7, rules: vec![] },
    ];
    spec
}

#[tokio::test]
async fn save_workflow_reads_back_its_boxes_arrows_and_rules_in_order() {
    let (store, workspace) = lab().await;
    let info = saved(&store, workspace, branching(), None).await;
    assert_eq!(info.workflow, branching());
    assert_eq!(info.workspace, workspace);
    assert_eq!(store.workflow(workspace, "Scan").await.unwrap(), Some(info.clone()));
    assert_eq!(store.workflows(workspace).await.unwrap(), vec![info]);
}

#[tokio::test]
async fn workflows_of_a_workspace_are_only_its_own_by_name() {
    let (store, workspace) = lab().await;
    let other = store.create_workspace("Home", "").await.unwrap().unwrap().id;
    for name in ["Zeta", "Alpha"] {
        saved(&store, workspace, workflow(name, &["Writer"]), None).await;
    }
    saved(&store, other, workflow("Alpha", &[]), None).await;
    let names: Vec<String> = store
        .workflows(workspace)
        .await
        .unwrap()
        .into_iter()
        .map(|info| info.workflow.name)
        .collect();
    assert_eq!(names, ["Alpha", "Zeta"]);
    assert_eq!(store.workflow(other, "Zeta").await.unwrap(), None);
}

#[tokio::test]
async fn save_workflow_a_name_the_workspace_holds_is_taken_and_changes_nothing() {
    let (store, workspace) = lab().await;
    let first = saved(&store, workspace, workflow("Scan", &["Writer"]), None).await;
    let again = store.save_workflow(workspace, branching(), None).await.unwrap();
    assert_eq!(again, WorkflowSave::NameTaken);
    assert_eq!(store.workflow(workspace, "Scan").await.unwrap(), Some(first));
}

#[tokio::test]
async fn save_workflow_over_a_workflow_the_workspace_lacks_is_not_found() {
    let (store, workspace) = lab().await;
    let save = store.save_workflow(workspace, branching(), Some("Ghost".into())).await.unwrap();
    assert_eq!(save, WorkflowSave::NotFound);
    assert_eq!(store.workflows(workspace).await.unwrap(), vec![]);
}

#[tokio::test]
async fn save_workflow_over_a_rename_replaces_the_old_name_and_its_boxes() {
    let (store, workspace) = lab().await;
    saved(&store, workspace, branching(), None).await;
    let edited = saved(&store, workspace, workflow("Sweep", &["Writer"]), Some("Scan")).await;
    assert_eq!(store.workflow(workspace, "Scan").await.unwrap(), None);
    assert_eq!(store.workflows(workspace).await.unwrap(), vec![edited]);
}

#[tokio::test]
async fn save_workflow_with_a_box_running_no_saved_playbook_names_its_index() {
    let (store, workspace) = lab().await;
    let spec = workflow("Scan", &["Writer", "Ghost"]);
    let save = store.save_workflow(workspace, spec, None).await.unwrap();
    assert_eq!(save, WorkflowSave::NoPlaybook(1));
    assert_eq!(store.workflows(workspace).await.unwrap(), vec![]);
}

#[tokio::test]
async fn remove_workflow_deletes_it_once_and_removing_its_workspace_deletes_the_rest() {
    let (store, workspace) = lab().await;
    for name in ["Scan", "Sweep"] {
        saved(&store, workspace, workflow(name, &["Writer"]), None).await;
    }
    assert!(store.remove_workflow(workspace, "Scan").await.unwrap());
    assert!(!store.remove_workflow(workspace, "Scan").await.unwrap());
    assert!(store.remove_workspace(workspace).await.unwrap());
    assert_eq!(store.workflows(workspace).await.unwrap(), vec![]);
    assert_eq!(store.remove_playbook("Writer").await.unwrap(), Removal::Removed);
}

#[tokio::test]
async fn start_workflow_run_records_a_run_of_the_workflow_that_steps_are_added_to() {
    let (store, workspace) = lab().await;
    saved(&store, workspace, branching(), None).await;
    let setup = RunSetup { max_turns: None, workspace: Some(workspace) };
    let (run, spec) =
        store.start_workflow_run("Scan", "console", "Go", setup).await.unwrap().unwrap();
    assert_eq!((run.workflow.as_deref(), run.playbook.as_str()), (Some("Scan"), ""));
    assert_eq!((run.steps_total, spec), (0, branching()));
    let step = |name: &str| StepSpec {
        name: name.into(),
        kind: StepKind::Model,
        model: None,
        instruction: String::new(),
        playbook: Some(name.into()),
        automatic: true,
    };
    assert_eq!(store.add_step(run.id, 1, step("Writer")).await.unwrap(), 0);
    assert_eq!(store.add_step(run.id, 7, step("Researcher")).await.unwrap(), 1);
    let (child, _) =
        store.start_workflow_run("Scan", "console", "Go", setup).await.unwrap().unwrap();
    store.record_started_run(run.id, 1, child.id).await.unwrap();
    let info = store.run_info(run.id).await.unwrap().unwrap();
    let started: Vec<_> =
        info.steps.iter().map(|step| (step.run, step.automatic, step.workflow_box)).collect();
    assert_eq!(started, [(None, true, Some(1)), (Some(child.id), true, Some(7))]);
}

#[tokio::test]
async fn start_workflow_run_of_a_workflow_the_workspace_lacks_records_nothing() {
    let (store, workspace) = lab().await;
    let setup = RunSetup { max_turns: None, workspace: Some(workspace) };
    let started = store.start_workflow_run("Ghost", "console", "Go", setup).await.unwrap();
    assert_eq!(started, None);
    assert_eq!(store.runs(None, None).await.unwrap(), vec![]);
}
