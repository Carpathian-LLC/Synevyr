use std::fs;
use std::path::Path;

use synevyr_protocol::Home;
use synevyr_protocol::python::ARCHIVE;
use synevyr_sandbox::SandboxError;

use super::{PythonRuntime, WorkspaceError, Workspaces};
use crate::state::Store;

/// Workspaces in a fresh temp folder, with a runtime archive that isn't there.
fn workspaces() -> (tempfile::TempDir, Workspaces) {
    let temp = tempfile::tempdir().unwrap();
    let home = Home::at(temp.path());
    let runtime = PythonRuntime::shipped_in(&temp.path().join("resources"), &home);
    let workspaces = Workspaces::new(home.workspaces(), runtime);
    (temp, workspaces)
}

#[test]
fn shipped_in_finds_the_archive_in_the_python_folder_and_unpacks_into_the_home() {
    let home = Home::at("/home/sam/.synevyr");
    let runtime = PythonRuntime::shipped_in(Path::new("/opt/synevyr"), &home);
    assert_eq!(runtime.archive, Path::new("/opt/synevyr/python").join(ARCHIVE));
    assert_eq!(runtime.unpack_into, home.runtimes());
}

#[tokio::test]
async fn of_no_playbook_is_the_general_workspace() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let general = workspaces.of(&store, None).await.unwrap().unwrap();
    assert_eq!(general.root(), temp.path().join("workspaces/general"));
}

#[tokio::test]
async fn of_a_playbook_is_its_own_numbered_folder_and_of_an_unknown_one_is_none() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let writer = workspaces.of(&store, Some("Writer")).await.unwrap().unwrap();
    let number = store.playbook_workspace("Writer").await.unwrap().unwrap();
    let expected = temp.path().join(format!("workspaces/playbook-{number}"));
    assert_eq!(writer.root(), expected);
    assert!(workspaces.of(&store, Some("Poet")).await.unwrap().is_none());
}

#[tokio::test]
async fn every_lists_the_general_workspace_first_then_each_playbook_by_name() {
    let (_temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let every = workspaces.every(&store).await.unwrap();
    let names: Vec<Option<&str>> = every.iter().map(|(name, _)| name.as_deref()).collect();
    let playbooks = store.playbooks().await.unwrap();
    let expected: Vec<Option<&str>> = [None]
        .into_iter()
        .chain(playbooks.iter().map(|info| Some(info.playbook.name.as_str())))
        .collect();
    assert_eq!(names, expected);
}

#[tokio::test]
async fn every_deletes_the_folder_of_a_removed_playbook_and_keeps_the_rest() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let writer = workspaces.of(&store, Some("Writer")).await.unwrap().unwrap();
    let researcher = workspaces.of(&store, Some("Researcher")).await.unwrap().unwrap();
    writer.write("draft.txt", "x").unwrap();
    researcher.write("notes.txt", "x").unwrap();
    workspaces.general().write("scratch.py", "x").unwrap();
    let stray = temp.path().join("workspaces/kept-by-hand.txt");
    fs::write(&stray, "x").unwrap();
    store.remove_playbook("Writer").await.unwrap();
    workspaces.every(&store).await.unwrap();
    assert!(!writer.root().exists());
    assert!(researcher.root().join("notes.txt").is_file());
    assert!(workspaces.general().root().join("scratch.py").is_file());
    assert!(stray.is_file());
}

#[tokio::test]
async fn every_keeps_folders_named_like_a_playbook_folder_but_not_one_and_newer_numbers() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let highest = store.playbook_workspaces().await.unwrap().highest;
    let root = temp.path().join("workspaces");
    let kept = ["playbook-07", "playbook-x", &format!("playbook-{}", highest + 1)];
    for name in kept {
        fs::create_dir_all(root.join(name)).unwrap();
    }
    workspaces.every(&store).await.unwrap();
    for name in kept {
        assert!(root.join(name).is_dir(), "{name} was deleted");
    }
}

#[tokio::test]
async fn python_without_the_archive_is_runtime_missing_every_time_it_is_asked() {
    let (_temp, workspaces) = workspaces();
    for _ in 0..2 {
        let missing = workspaces.python().await.err().unwrap();
        let expected = matches!(missing, WorkspaceError::Sandbox(SandboxError::RuntimeMissing(_)));
        assert!(expected, "{missing:?}");
    }
}
