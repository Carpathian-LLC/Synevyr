use synevyr_protocol::methods::{BoxWork, PlaybookInfo, PlaybookSpec, StepKind, StepStatus};
use synevyr_testkit::workflow_of as workflow;

use super::{COMMAND_MIGRATION, Placement, PlaybookSave, Removal};
use crate::fixtures::{playbook, spec};
use crate::state::tests::migrated_before;
use crate::state::{StateError, Store, WorkflowSave};

impl Store {
    /// Saves `spec` over the playbook `replaces` names, or as a new one, for a test that needs
    /// it saved. It panics when the save is refused.
    pub(crate) async fn save_playbook(
        &self,
        spec: PlaybookSpec,
        replaces: Option<&str>,
    ) -> Result<PlaybookInfo, StateError> {
        self.save_placed(spec, replaces, Placement::default()).await
    }

    /// Saves `spec` as [`Store::save_playbook`] does, where `placement` puts it.
    pub(crate) async fn save_placed(
        &self,
        spec: PlaybookSpec,
        replaces: Option<&str>,
        placement: Placement,
    ) -> Result<PlaybookInfo, StateError> {
        let replaces = replaces.map(str::to_owned);
        match self.save_playbook_over(spec, replaces, Vec::new(), placement).await? {
            PlaybookSave::Saved(info) => Ok(*info),
            refused @ (PlaybookSave::NameTaken
            | PlaybookSave::NoSkill(_)
            | PlaybookSave::NoTool(_)) => {
                panic!("a fixture's playbook was refused: {refused:?}")
            }
        }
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
    assert!(["Researcher", "Writer"].iter().all(|name| listed.contains(name)));
    assert!(!listed.contains(&"Blue team"), "{listed:?}");
    assert!(playbooks.iter().all(|info| info.playbook.model.is_none()));
    assert!(playbooks.iter().all(|info| !info.playbook.instructions.is_empty()));
}

#[tokio::test]
async fn playbooks_of_a_new_store_file_the_first_starters_under_their_categories() {
    let store = Store::in_memory().unwrap();
    let first = [("Writer", "Writing"), ("Researcher", "Research")];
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
    assert!(writer == ["command.run"] && writer_preauthorized.is_empty());
    let researcher = tools("Researcher").await;
    assert_eq!(researcher.0, ["web.fetch", "time.now", "math.calculate", "command.run"]);
    assert_eq!(researcher.1, ["web.fetch"]);
}

/// Every playbook saved before `command.run` existed offers it after its own tools, still
/// asking first, and one that already offers it keeps the one it has.
#[tokio::test]
async fn command_migration_offers_command_run_last_to_every_playbook_once() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let old = migrated_before(&path, COMMAND_MIGRATION);
    old.execute_batch(
        "INSERT INTO playbooks (name, description, instructions, model, updated_at)
         VALUES ('Mine', '', '', NULL, 1), ('Scans', '', '', NULL, 1);
         INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
         VALUES ('Mine', 0, 'time.now', 0), ('Scans', 0, 'command.run', 1);",
    )
    .unwrap();
    drop(old);
    let store = Store::open(&path).unwrap();
    let mine = store.playbook("Mine").await.unwrap().unwrap().playbook;
    let offered = vec!["time.now".to_owned(), "command.run".into()];
    assert_eq!((mine.tools, mine.preauthorized), (offered, vec![]));
    let scans = store.playbook("Scans").await.unwrap().unwrap().playbook;
    let kept = vec!["command.run".to_owned()];
    assert_eq!((scans.tools, scans.preauthorized), (kept.clone(), kept));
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
    let taken = store.save_playbook_over(
        playbook("Writer", &[], &[]),
        None,
        Vec::new(),
        Placement::default(),
    );
    assert_eq!(taken.await.unwrap(), PlaybookSave::NameTaken);
    let renamed_onto = store.save_playbook_over(
        playbook("Writer", &[], &[]),
        Some("Researcher".into()),
        Vec::new(),
        Placement::default(),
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
    let saved = store.save_playbook_over(spec, None, Vec::new(), Placement::default()).await;
    assert_eq!(saved.unwrap(), PlaybookSave::NoSkill("Ghost".into()));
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

/// Saves a workflow called `name`, in a new workspace of that name, whose one box runs the
/// playbook `runs`, and returns the workspace's id.
async fn running(store: &Store, name: &str, runs: &str) -> u64 {
    let workspace = store.create_workspace(name, "").await.unwrap().unwrap().id;
    let saved = store.save_workflow(workspace, workflow(name, &[runs]), None).await.unwrap();
    assert!(matches!(saved, WorkflowSave::Saved(_)), "{saved:?}");
    workspace
}

#[tokio::test]
async fn save_playbook_over_a_rename_moves_the_workflow_boxes_that_run_it() {
    let store = Store::in_memory().unwrap();
    let workspace = running(&store, "review", "Writer").await;
    let renamed = playbook("Editor", &[], &[]);
    store.save_playbook(renamed, Some("Writer")).await.unwrap();
    assert_eq!(store.playbook("Writer").await.unwrap(), None);
    let saved = store.workflow(workspace, "review").await.unwrap().unwrap().workflow;
    assert_eq!(saved.boxes[0].work, BoxWork::Playbook { playbook: "Editor".into() });
}

#[tokio::test]
async fn remove_playbook_a_workflow_runs_names_the_workflows_and_keeps_it() {
    let store = Store::in_memory().unwrap();
    for name in ["review", "audit"] {
        running(&store, name, "Writer").await;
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

/// A run of `Writer`, whose approval comes first and whose model step takes on `Writer`,
/// waiting at its approval.
async fn waiting_run_using_writer(store: &Store) -> u64 {
    let writer = spec("Writer", &[("Check", StepKind::Approval), ("Draft", StepKind::Model)]);
    let saved = store.save_playbook(writer, Some("Writer")).await.unwrap();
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
