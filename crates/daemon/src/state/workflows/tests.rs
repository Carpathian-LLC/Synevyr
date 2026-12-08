use synevyr_protocol::methods::{StepKind, StepSpec, WorkflowInfo, WorkflowSpec};

use crate::state::{StateError, Store, WorkflowSave};

impl Store {
    /// Saves `spec` as a new workflow, for a test that needs one saved before it starts. It
    /// panics when the save is refused, since `workflow.save` never saves over a workflow.
    pub(crate) async fn save_workflow(
        &self,
        spec: WorkflowSpec,
    ) -> Result<WorkflowInfo, StateError> {
        match self.save_workflow_over(spec, None).await? {
            WorkflowSave::Saved(info) => Ok(info),
            refused @ (WorkflowSave::NameTaken | WorkflowSave::NoPlaybook(..)) => {
                panic!("a fixture's workflow was refused: {refused:?}")
            }
        }
    }
}

pub(crate) fn spec(name: &str, steps: &[(&str, StepKind)]) -> WorkflowSpec {
    WorkflowSpec {
        name: name.into(),
        description: format!("{name} things"),
        steps: steps
            .iter()
            .map(|(step, kind)| StepSpec {
                name: (*step).into(),
                kind: *kind,
                model: (*kind == StepKind::Model).then(|| "p/m".to_owned()),
                instruction: if *kind == StepKind::Model {
                    format!("Do {step}")
                } else {
                    String::new()
                },
                playbook: None,
            })
            .collect(),
    }
}

#[tokio::test]
async fn save_workflow_then_list_returns_its_steps_in_order() {
    let store = Store::in_memory().unwrap();
    let saved = spec("review", &[("Read", StepKind::Model), ("Check", StepKind::Approval)]);
    let info = store.save_workflow(saved.clone()).await.unwrap();
    assert_eq!((info.name.as_str(), &info.steps), ("review", &saved.steps));
    assert_eq!(info.last_run, None);
    assert_eq!(store.workflows().await.unwrap(), [info]);
}

#[tokio::test]
async fn save_workflow_over_its_own_name_replaces_every_step() {
    let store = Store::in_memory().unwrap();
    store
        .save_workflow(spec("w", &[("a", StepKind::Model), ("b", StepKind::Model)]))
        .await
        .unwrap();
    store
        .save_workflow_over(spec("w", &[("c", StepKind::Approval)]), Some("w".into()))
        .await
        .unwrap();
    let workflows = store.workflows().await.unwrap();
    assert_eq!(workflows.len(), 1);
    let names: Vec<&str> = workflows[0].steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["c"]);
}

/// A playbook removed after `workflow.save` checked it, and before the store wrote the steps.
#[tokio::test]
async fn save_workflow_over_with_a_step_naming_no_saved_playbook_names_that_step() {
    let store = Store::in_memory().unwrap();
    let mut workflow = spec("review", &[("Draft", StepKind::Model), ("Polish", StepKind::Model)]);
    workflow.steps[1].playbook = Some("Ghost".into());
    let saved = store.save_workflow_over(workflow, None).await.unwrap();
    assert_eq!(saved, WorkflowSave::NoPlaybook(1, "Ghost".into()));
    assert_eq!(store.workflow("review").await.unwrap(), None);
}

#[tokio::test]
async fn workflows_are_listed_by_name() {
    let store = Store::in_memory().unwrap();
    for name in ["zeta", "alpha"] {
        store.save_workflow(spec(name, &[("s", StepKind::Model)])).await.unwrap();
    }
    let names: Vec<String> = store.workflows().await.unwrap().into_iter().map(|w| w.name).collect();
    assert_eq!(names, ["alpha", "zeta"]);
}

#[tokio::test]
async fn remove_workflow_deletes_it_and_reports_whether_it_existed() {
    let store = Store::in_memory().unwrap();
    store.save_workflow(spec("w", &[("s", StepKind::Model)])).await.unwrap();
    assert!(store.remove_workflow("w").await.unwrap());
    assert!(!store.remove_workflow("w").await.unwrap());
    assert_eq!(store.workflow("w").await.unwrap(), None);
}

#[tokio::test]
async fn remove_workflow_keeps_its_runs() {
    let store = Store::in_memory().unwrap();
    let info = store.save_workflow(spec("w", &[("s", StepKind::Model)])).await.unwrap();
    let run = store.start_run(&info, "app", "hi").await.unwrap();
    store.remove_workflow("w").await.unwrap();
    assert!(store.run_info(run.id).await.unwrap().is_some());
}

#[tokio::test]
async fn workflow_last_run_is_its_newest() {
    let store = Store::in_memory().unwrap();
    let info = store.save_workflow(spec("w", &[("s", StepKind::Model)])).await.unwrap();
    store.start_run(&info, "app", "first").await.unwrap();
    let second = store.start_run(&info, "agent", "second").await.unwrap();
    let listed = store.workflow("w").await.unwrap().unwrap();
    assert_eq!(listed.last_run, Some(second));
}
