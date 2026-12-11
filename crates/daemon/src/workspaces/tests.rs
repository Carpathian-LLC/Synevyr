use std::fs;
use std::path::Path;

use synevyr_protocol::Home;
use synevyr_protocol::python::ARCHIVE;
use synevyr_sandbox::SandboxError;

use super::{PythonRuntime, WorkspaceError, Workspaces, retitled};
use crate::state::{Store, WorkspaceRename};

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
async fn every_of_a_new_store_is_empty_and_makes_no_folder() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    assert_eq!(workspaces.every(&store).await.unwrap().len(), 0);
    assert!(!temp.path().join("workspaces").exists());
}

#[tokio::test]
async fn create_lays_the_folder_out_like_a_repository() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let made = workspaces.create(&store, "Site", "The shop's website.").await.unwrap();
    let (row, folder) = made.unwrap();
    assert_eq!(folder.root(), temp.path().join(format!("workspaces/{}", row.id)));
    let readme = fs::read_to_string(folder.root().join("README.md")).unwrap();
    assert!(readme.starts_with("# Site\n\nThe shop's website.\n\n"), "{readme}");
    assert!(readme.contains("`files/`") && readme.contains("`notes/`"), "{readme}");
    assert!(folder.root().join("files").is_dir());
    assert!(folder.root().join("notes").is_dir());
}

#[tokio::test]
async fn create_with_a_taken_name_is_none_and_makes_no_folder() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    workspaces.create(&store, "Site", "").await.unwrap().unwrap();
    assert!(workspaces.create(&store, "Site", "").await.unwrap().is_none());
    let folders = fs::read_dir(temp.path().join("workspaces")).unwrap().count();
    assert_eq!(folders, 1);
}

#[tokio::test]
async fn create_that_cannot_make_the_folder_keeps_no_workspace() {
    let (temp, workspaces) = workspaces();
    fs::write(temp.path().join("workspaces"), "a file where the folder goes").unwrap();
    let store = Store::in_memory().unwrap();
    assert!(workspaces.create(&store, "Site", "").await.is_err());
    assert_eq!(store.workspaces().await.unwrap().workspaces, []);
}

#[tokio::test]
async fn of_finds_a_workspace_by_id_and_an_unknown_id_is_none() {
    let (_temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let (row, folder) = workspaces.create(&store, "Site", "").await.unwrap().unwrap();
    assert_eq!(workspaces.of(&store, row.id).await.unwrap(), Some((row, folder)));
    assert_eq!(workspaces.of(&store, 99).await.unwrap(), None);
}

#[tokio::test]
async fn rename_swaps_the_readme_heading_and_keeps_the_rest() {
    let (_temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let (row, folder) = workspaces.create(&store, "Site", "About it.").await.unwrap().unwrap();
    let renamed = workspaces.rename(&store, row.id, "Shop").await.unwrap();
    assert_eq!(renamed, WorkspaceRename::Renamed { old: "Site".into() });
    let readme = fs::read_to_string(folder.root().join("README.md")).unwrap();
    assert!(readme.starts_with("# Shop\n\nAbout it.\n\n"), "{readme}");
}

#[tokio::test]
async fn rename_leaves_a_readme_the_person_rewrote_and_one_that_is_gone() {
    let (_temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let (row, folder) = workspaces.create(&store, "Site", "").await.unwrap().unwrap();
    fs::write(folder.root().join("README.md"), "My own notes.\n").unwrap();
    workspaces.rename(&store, row.id, "Shop").await.unwrap();
    assert_eq!(fs::read_to_string(folder.root().join("README.md")).unwrap(), "My own notes.\n");
    fs::remove_file(folder.root().join("README.md")).unwrap();
    let renamed = workspaces.rename(&store, row.id, "Store").await.unwrap();
    assert_eq!(renamed, WorkspaceRename::Renamed { old: "Shop".into() });
    assert!(!folder.root().join("README.md").exists());
}

#[test]
fn retitled_swaps_only_a_whole_first_line_heading() {
    assert_eq!(retitled("# Site\n\nx", "Site", "Shop").as_deref(), Some("# Shop\n\nx"));
    assert_eq!(retitled("# Site", "Site", "Shop").as_deref(), Some("# Shop"));
    assert_eq!(retitled("# Sites\n", "Site", "Shop"), None);
    assert_eq!(retitled("Site\n", "Site", "Shop"), None);
}

#[tokio::test]
async fn clear_deletes_everything_and_lays_the_folder_out_again() {
    let (_temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let (row, folder) = workspaces.create(&store, "Site", "About it.").await.unwrap().unwrap();
    folder.write("files/page.html", "x").unwrap();
    folder.write("README.md", "Rewritten.\n").unwrap();
    folder.write("out.txt", "y").unwrap();
    workspaces.clear(&row).await.unwrap();
    let paths: Vec<String> = folder.files().unwrap().files.into_iter().map(|f| f.path).collect();
    assert_eq!(paths, ["README.md"]);
    let readme = fs::read_to_string(folder.root().join("README.md")).unwrap();
    assert!(readme.starts_with("# Site\n\nAbout it.\n\n"), "{readme}");
    assert!(folder.root().join("files").is_dir() && folder.root().join("notes").is_dir());
}

#[tokio::test]
async fn remove_deletes_the_folder_and_the_workspace() {
    let (_temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let (row, folder) = workspaces.create(&store, "Site", "").await.unwrap().unwrap();
    folder.write("files/page.html", "x").unwrap();
    assert!(workspaces.remove(&store, row.id).await.unwrap());
    assert!(!folder.root().exists());
    assert!(!workspaces.remove(&store, row.id).await.unwrap());
}

#[tokio::test]
async fn every_lists_by_name_and_deletes_a_removed_workspaces_leftover_folder() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let (shop, _) = workspaces.create(&store, "Shop", "").await.unwrap().unwrap();
    let (garden, kept) = workspaces.create(&store, "Garden", "").await.unwrap().unwrap();
    store.remove_workspace(shop.id).await.unwrap();
    let leftover = workspaces.folder(shop.id);
    let stray = temp.path().join("workspaces/kept-by-hand.txt");
    fs::write(&stray, "x").unwrap();
    let every = workspaces.every(&store).await.unwrap();
    assert_eq!(every, [(garden, kept.clone())]);
    assert!(!leftover.root().exists());
    assert!(kept.root().join("README.md").is_file());
    assert!(stray.is_file());
}

#[tokio::test]
async fn every_keeps_folders_named_almost_like_an_id_and_newer_ids() {
    let (temp, workspaces) = workspaces();
    let store = Store::in_memory().unwrap();
    let root = temp.path().join("workspaces");
    let kept = ["07", "x", "general", "playbook-1", "1"];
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
