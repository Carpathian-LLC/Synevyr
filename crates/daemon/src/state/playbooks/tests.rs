use synevyr_protocol::methods::{PlaybookInfo, PlaybookSpec, StepKind, StepStatus};

use super::{PlaybookSave, Removal};
use crate::state::workflows::tests::spec;
use crate::state::{StateError, Store};

impl Store {
    /// Saves `spec` over the playbook `replaces` names, or as a new one, for a test that needs
    /// it saved. It panics when the save is refused.
    pub(crate) async fn save_playbook(
        &self,
        spec: PlaybookSpec,
        replaces: Option<&str>,
    ) -> Result<PlaybookInfo, StateError> {
        match self.save_playbook_over(spec, replaces.map(str::to_owned), Vec::new()).await? {
            PlaybookSave::Saved(info) => Ok(*info),
            refused @ (PlaybookSave::NameTaken
            | PlaybookSave::NoSkill(_)
            | PlaybookSave::NoTool(_)) => {
                panic!("a fixture's playbook was refused: {refused:?}")
            }
        }
    }
}

pub(crate) fn playbook(name: &str, tools: &[&str], preauthorized: &[&str]) -> PlaybookSpec {
    PlaybookSpec {
        name: name.into(),
        description: format!("{name} things"),
        category: "Testing".into(),
        instructions: format!("Be a {name}."),
        skills: vec![],
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        preauthorized: preauthorized.iter().map(|tool| (*tool).to_owned()).collect(),
        model: None,
    }
}

fn names(playbooks: &[PlaybookInfo]) -> Vec<&str> {
    playbooks.iter().map(|info| info.playbook.name.as_str()).collect()
}

#[tokio::test]
async fn playbooks_of_a_new_store_are_the_starters_by_name_with_no_model() {
    let store = Store::in_memory().unwrap();
    let playbooks = store.playbooks().await.unwrap();
    let listed = names(&playbooks);
    assert!(listed.is_sorted(), "{listed:?}");
    assert!(["Blue team", "Researcher", "Writer"].iter().all(|name| listed.contains(name)));
    assert!(playbooks.iter().all(|info| info.playbook.model.is_none()));
    assert!(playbooks.iter().all(|info| !info.playbook.instructions.is_empty()));
}

#[tokio::test]
async fn playbooks_of_a_new_store_file_the_first_starters_under_their_categories() {
    let store = Store::in_memory().unwrap();
    let first = [("Writer", "Writing"), ("Researcher", "Research"), ("Blue team", "Defense")];
    for (name, category) in first {
        let saved = store.playbook(name).await.unwrap().unwrap().playbook;
        assert_eq!(saved.category, category, "{name}");
    }
}

#[tokio::test]
async fn playbook_starters_offer_the_tools_their_roles_need() {
    let store = Store::in_memory().unwrap();
    let tools = |name: &str| {
        let store = store.clone();
        let name = name.to_owned();
        async move {
            let spec = store.playbook(&name).await.unwrap().unwrap().playbook;
            (spec.tools, spec.preauthorized)
        }
    };
    let (writer, writer_preauthorized) = tools("Writer").await;
    assert!(writer.is_empty() && writer_preauthorized.is_empty());
    let researcher = tools("Researcher").await;
    assert_eq!(researcher.0, ["web.fetch", "time.now", "math.calculate"]);
    assert_eq!(researcher.1, ["web.fetch"]);
    let blue = tools("Blue team").await;
    assert_eq!(blue.0, ["web.fetch", "time.now", "math.calculate", "runs.read_output"]);
    assert_eq!(blue.1, Vec::<String>::new());
}

#[tokio::test]
async fn open_seeds_the_starters_once_so_an_edit_and_a_delete_survive_a_reopen() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let store = Store::open(&path).unwrap();
    let starters = store.playbooks().await.unwrap();
    assert_eq!(store.remove_playbook("Writer").await.unwrap(), Removal::Removed);
    let edited = playbook("Researcher", &["time.now"], &[]);
    store.save_playbook(edited.clone(), Some("Researcher")).await.unwrap();
    drop(store);
    let reopened = Store::open(&path).unwrap();
    let playbooks = reopened.playbooks().await.unwrap();
    let kept: Vec<&str> = names(&starters).into_iter().filter(|name| *name != "Writer").collect();
    assert_eq!(names(&playbooks), kept);
    assert_eq!(reopened.playbook("Researcher").await.unwrap().unwrap().playbook, edited);
}

#[tokio::test]
async fn save_playbook_over_a_name_another_playbook_holds_changes_nothing() {
    let store = Store::in_memory().unwrap();
    let before = store.playbook("Writer").await.unwrap();
    let taken = store.save_playbook_over(playbook("Writer", &[], &[]), None, Vec::new());
    assert_eq!(taken.await.unwrap(), PlaybookSave::NameTaken);
    let renamed_onto = store.save_playbook_over(
        playbook("Writer", &[], &[]),
        Some("Researcher".into()),
        Vec::new(),
    );
    assert_eq!(renamed_onto.await.unwrap(), PlaybookSave::NameTaken);
    assert_eq!(store.playbook("Writer").await.unwrap(), before);
    assert!(store.playbook("Researcher").await.unwrap().is_some());
}

/// A skill removed or renamed after `playbook.save` read the list, and before the store wrote
/// the playbook.
#[tokio::test]
async fn save_playbook_over_including_a_skill_no_longer_saved_names_it_and_changes_nothing() {
    let store = Store::in_memory().unwrap();
    let mut spec = playbook("Analyst", &[], &[]);
    spec.skills = vec!["Plain language".into(), "Ghost".into()];
    let saved = store.save_playbook_over(spec, None, Vec::new()).await.unwrap();
    assert_eq!(saved, PlaybookSave::NoSkill("Ghost".into()));
    assert_eq!(store.playbook("Analyst").await.unwrap(), None);
}

#[tokio::test]
async fn save_playbook_over_keeps_tool_order_and_marks_only_preauthorized_ones() {
    let store = Store::in_memory().unwrap();
    let spec = playbook("Analyst", &["time.now", "web.fetch"], &["web.fetch"]);
    let saved = store.save_playbook(spec.clone(), None).await.unwrap();
    assert_eq!(saved.playbook, spec);
    assert_eq!(store.playbook("Analyst").await.unwrap().unwrap(), saved);
}

#[tokio::test]
async fn save_playbook_over_a_rename_moves_the_workflow_steps_that_use_it() {
    let store = Store::in_memory().unwrap();
    let mut workflow = spec("review", &[("Draft", StepKind::Model)]);
    if let Some(step) = workflow.steps.first_mut() {
        step.playbook = Some("Writer".into());
    }
    store.save_workflow(workflow).await.unwrap();
    let renamed = playbook("Editor", &[], &[]);
    store.save_playbook(renamed, Some("Writer")).await.unwrap();
    assert_eq!(store.playbook("Writer").await.unwrap(), None);
    let steps = store.workflow("review").await.unwrap().unwrap().steps;
    assert_eq!(steps[0].playbook.as_deref(), Some("Editor"));
}

#[tokio::test]
async fn remove_playbook_a_workflow_uses_names_the_workflows_and_keeps_it() {
    let store = Store::in_memory().unwrap();
    for name in ["review", "audit"] {
        let mut workflow = spec(name, &[("Draft", StepKind::Model), ("Polish", StepKind::Model)]);
        for step in &mut workflow.steps {
            step.playbook = Some("Writer".into());
        }
        store.save_workflow(workflow).await.unwrap();
    }
    let removal = store.remove_playbook("Writer").await.unwrap();
    assert_eq!(removal, Removal::InUse(vec!["audit".into(), "review".into()]));
    assert!(store.playbook("Writer").await.unwrap().is_some());
}

#[tokio::test]
async fn remove_playbook_no_playbook_has_that_name_is_not_found() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.remove_playbook("Ghost").await.unwrap(), Removal::NotFound);
}

/// A run of `review`, whose approval comes first and whose model step takes on `Writer`,
/// waiting at its approval.
async fn waiting_run_using_writer(store: &Store) -> u64 {
    let mut workflow = spec("review", &[("Check", StepKind::Approval), ("Draft", StepKind::Model)]);
    if let Some(step) = workflow.steps.get_mut(1) {
        step.playbook = Some("Writer".into());
    }
    let saved = store.save_workflow(workflow).await.unwrap();
    let id = store.start_run(&saved, "app", "in").await.unwrap().id;
    store.begin_step(id, 0, StepStatus::Waiting).await.unwrap();
    id
}

/// The playbook each step of the first waiting run takes on.
async fn waiting_playbooks(store: &Store) -> Vec<Option<String>> {
    let plans = store.waiting_runs().await.unwrap();
    plans[0].steps.iter().map(|step| step.playbook.clone()).collect()
}

#[tokio::test]
async fn start_run_keeps_each_steps_playbook_for_the_run() {
    let store = Store::in_memory().unwrap();
    waiting_run_using_writer(&store).await;
    assert_eq!(waiting_playbooks(&store).await, [None, Some("Writer".to_owned())]);
}

#[tokio::test]
async fn run_info_names_the_playbook_each_step_takes_on() {
    let store = Store::in_memory().unwrap();
    let id = waiting_run_using_writer(&store).await;
    let info = store.run_info(id).await.unwrap().unwrap();
    let playbooks: Vec<Option<&str>> =
        info.steps.iter().map(|step| step.playbook.as_deref()).collect();
    assert_eq!(playbooks, [None, Some("Writer")]);
}

#[tokio::test]
async fn save_playbook_over_a_rename_moves_the_unfinished_run_steps_that_use_it() {
    let store = Store::in_memory().unwrap();
    waiting_run_using_writer(&store).await;
    store.save_playbook(playbook("Editor", &[], &[]), Some("Writer")).await.unwrap();
    assert_eq!(waiting_playbooks(&store).await, [None, Some("Editor".to_owned())]);
}
