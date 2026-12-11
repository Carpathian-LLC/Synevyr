use super::{WorkspaceRename, WorkspaceRow};
use crate::state::Store;

#[tokio::test]
async fn store_starts_with_no_workspace() {
    let store = Store::in_memory().unwrap();
    let numbered = store.workspaces().await.unwrap();
    assert_eq!((numbered.workspaces.len(), numbered.highest), (0, 0));
}

#[tokio::test]
async fn create_workspace_saves_it_and_refuses_a_taken_name() {
    let store = Store::in_memory().unwrap();
    let site = store.create_workspace("Site", "The shop's website.").await.unwrap().unwrap();
    let expected =
        WorkspaceRow { id: 1, name: "Site".into(), description: "The shop's website.".into() };
    assert_eq!(site, expected);
    assert_eq!(store.workspace(1).await.unwrap(), Some(expected));
    assert_eq!(store.create_workspace("Site", "").await.unwrap(), None);
    assert_eq!(store.workspaces().await.unwrap().workspaces.len(), 1);
}

#[tokio::test]
async fn workspaces_lists_them_by_name() {
    let store = Store::in_memory().unwrap();
    for name in ["Shop", "Garden", "Notes"] {
        store.create_workspace(name, "").await.unwrap().unwrap();
    }
    let names: Vec<String> =
        store.workspaces().await.unwrap().workspaces.into_iter().map(|row| row.name).collect();
    assert_eq!(names, ["Garden", "Notes", "Shop"]);
}

#[tokio::test]
async fn rename_workspace_keeps_the_id_and_returns_the_old_name() {
    let store = Store::in_memory().unwrap();
    let site = store.create_workspace("Site", "").await.unwrap().unwrap();
    let renamed = store.rename_workspace(site.id, "Shop").await.unwrap();
    assert_eq!(renamed, WorkspaceRename::Renamed { old: "Site".into() });
    assert_eq!(store.workspace(site.id).await.unwrap().unwrap().name, "Shop");
    let same = store.rename_workspace(site.id, "Shop").await.unwrap();
    assert_eq!(same, WorkspaceRename::Renamed { old: "Shop".into() });
}

#[tokio::test]
async fn rename_workspace_refuses_a_taken_name_and_an_unknown_id() {
    let store = Store::in_memory().unwrap();
    let site = store.create_workspace("Site", "").await.unwrap().unwrap();
    store.create_workspace("Shop", "").await.unwrap().unwrap();
    assert_eq!(store.rename_workspace(site.id, "Shop").await.unwrap(), WorkspaceRename::NameTaken);
    assert_eq!(store.rename_workspace(9, "Other").await.unwrap(), WorkspaceRename::NotFound);
    assert_eq!(store.workspace(site.id).await.unwrap().unwrap().name, "Site");
}

#[tokio::test]
async fn remove_workspace_deletes_it_and_never_gives_its_id_again() {
    let store = Store::in_memory().unwrap();
    let site = store.create_workspace("Site", "").await.unwrap().unwrap();
    assert!(store.remove_workspace(site.id).await.unwrap());
    assert!(!store.remove_workspace(site.id).await.unwrap());
    assert_eq!(store.workspace(site.id).await.unwrap(), None);
    let numbered = store.workspaces().await.unwrap();
    assert_eq!((numbered.workspaces.len(), numbered.highest), (0, site.id));
    let again = store.create_workspace("Site", "").await.unwrap().unwrap();
    assert!(again.id > site.id, "{} reused {}", again.id, site.id);
}
