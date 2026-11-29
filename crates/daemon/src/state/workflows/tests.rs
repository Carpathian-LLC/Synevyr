use synevyr_protocol::methods::{StepKind, StepSpec, WorkflowSpec};

use crate::state::Store;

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
async fn save_workflow_with_the_same_name_replaces_every_step() {
    let store = Store::in_memory().unwrap();
    store
        .save_workflow(spec("w", &[("a", StepKind::Model), ("b", StepKind::Model)]))
        .await
        .unwrap();
    store.save_workflow(spec("w", &[("c", StepKind::Approval)])).await.unwrap();
    let workflows = store.workflows().await.unwrap();
    assert_eq!(workflows.len(), 1);
    let names: Vec<&str> = workflows[0].steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["c"]);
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
