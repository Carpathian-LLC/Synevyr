use synevyr_protocol::methods::{PlaybookInfo, PlaybookSpec};

use crate::fixtures::playbook;
use crate::state::{Placement, PlaybookSave, Sent, Store};

/// A store with the workspace "Blog", by id.
async fn store_with_blog() -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    let blog = store.create_workspace("Blog", "").await.unwrap().unwrap();
    (store, blog.id)
}

/// Copies the playbook `source` as `copy` into `workspace`, or into the Library for `None`.
async fn copied(store: &Store, source: &str, copy: &str, workspace: Option<u64>) -> PlaybookInfo {
    let spec = PlaybookSpec { name: copy.into(), ..held(store, source).await.playbook };
    let placement = Placement { workspace, copy_of: Some(source.into()), ..Placement::default() };
    store.save_placed(spec, None, placement).await.unwrap()
}

async fn held(store: &Store, name: &str) -> PlaybookInfo {
    store.playbook(name).await.unwrap().unwrap()
}

/// Saves `name` again with new instructions, as an edit in place.
async fn edited(store: &Store, name: &str, instructions: &str) -> PlaybookInfo {
    let spec =
        PlaybookSpec { instructions: instructions.into(), ..held(store, name).await.playbook };
    store.save_playbook(spec, Some(name)).await.unwrap()
}

#[tokio::test]
async fn library_migration_keeps_every_playbook_saved_before_in_the_playbook_library() {
    let store = Store::in_memory().unwrap();
    let playbooks = store.playbooks().await.unwrap();
    assert_ne!(playbooks, []);
    for info in playbooks {
        let place = (info.workspace, info.copied_from.as_deref(), info.behind);
        assert_eq!(place, (None, None, false), "{}", info.playbook.name);
    }
}

#[tokio::test]
async fn save_placed_in_a_workspace_puts_a_new_playbook_there_and_an_edit_leaves_it() {
    let (store, blog) = store_with_blog().await;
    let placement = Placement { workspace: Some(blog), ..Placement::default() };
    let saved = store.save_placed(playbook("Drafts", &[], &[]), None, placement).await.unwrap();
    assert_eq!(saved.workspace, Some(blog));
    let renamed = PlaybookSpec { name: "Posts".into(), ..saved.playbook };
    let edit = store.save_placed(renamed, Some("Drafts"), Placement::default()).await.unwrap();
    assert_eq!(edit.workspace, Some(blog));
}

#[tokio::test]
async fn copy_of_a_library_playbook_into_a_workspace_follows_it_and_is_current() {
    let (store, blog) = store_with_blog().await;
    let copy = copied(&store, "Writer", "Blog writer", Some(blog)).await;
    assert_eq!(copy.workspace, Some(blog));
    assert_eq!((copy.copied_from.as_deref(), copy.behind), (Some("Writer"), false));
    assert_eq!(copy.playbook.instructions, held(&store, "Writer").await.playbook.instructions);
    assert_eq!(held(&store, "Writer").await.copied_from, None);
}

#[tokio::test]
async fn copy_is_behind_once_its_library_playbook_changes_and_current_after_an_update() {
    let (store, blog) = store_with_blog().await;
    copied(&store, "Writer", "Blog writer", Some(blog)).await;
    edited(&store, "Blog writer", "Write for the blog.").await;
    assert!(!held(&store, "Blog writer").await.behind, "editing the copy isn't a change to take");
    edited(&store, "Writer", "Write plainly.").await;
    assert!(held(&store, "Blog writer").await.behind);
    let spec = PlaybookSpec { name: "Blog writer".into(), ..held(&store, "Writer").await.playbook };
    let placement = Placement { copy_of: Some("Writer".into()), ..Placement::default() };
    let updated = store.save_placed(spec, Some("Blog writer"), placement).await.unwrap();
    assert_eq!(updated.playbook.instructions, "Write plainly.");
    assert_eq!((updated.workspace, updated.behind), (Some(blog), false));
}

#[tokio::test]
async fn copy_stays_current_when_its_library_playbook_is_written_again_unchanged() {
    let (store, blog) = store_with_blog().await;
    let sent = Sent { level: "red-team".into(), item: playbook("Recon", &[], &[]) };
    store.keep_carpathian(vec![sent.clone()], Vec::new()).await.unwrap();
    copied(&store, "Recon", "Blog recon", Some(blog)).await;
    store.keep_carpathian(vec![sent], Vec::new()).await.unwrap();
    assert!(!held(&store, "Blog recon").await.behind);
}

#[tokio::test]
async fn copy_of_a_workspace_playbook_into_the_library_makes_the_workspace_one_follow_it() {
    let (store, blog) = store_with_blog().await;
    let placement = Placement { workspace: Some(blog), ..Placement::default() };
    store.save_placed(playbook("Drafts", &[], &[]), None, placement).await.unwrap();
    let library = copied(&store, "Drafts", "Shared drafts", None).await;
    assert_eq!((library.workspace, library.copied_from), (None, None));
    let drafts = held(&store, "Drafts").await;
    assert_eq!((drafts.copied_from.as_deref(), drafts.behind), (Some("Shared drafts"), false));
}

#[tokio::test]
async fn copy_between_two_library_playbooks_ties_neither_to_the_other() {
    let store = Store::in_memory().unwrap();
    let copy = copied(&store, "Writer", "Writer two", None).await;
    assert_eq!((copy.workspace, copy.copied_from), (None, None));
    assert_eq!(held(&store, "Writer").await.copied_from, None);
}

#[tokio::test]
async fn copy_follows_its_library_playbooks_rename_and_follows_nothing_once_it_is_deleted() {
    let (store, blog) = store_with_blog().await;
    copied(&store, "Writer", "Blog writer", Some(blog)).await;
    let renamed = PlaybookSpec { name: "Editor".into(), ..held(&store, "Writer").await.playbook };
    store.save_playbook(renamed, Some("Writer")).await.unwrap();
    assert_eq!(held(&store, "Blog writer").await.copied_from.as_deref(), Some("Editor"));
    store.remove_playbook("Editor").await.unwrap();
    let copy = held(&store, "Blog writer").await;
    assert_eq!((copy.copied_from, copy.behind), (None, false));
}

#[tokio::test]
async fn remove_workspace_deletes_its_playbooks_but_keeps_one_another_workflow_runs() {
    let (store, blog) = store_with_blog().await;
    let shop = store.create_workspace("Shop", "").await.unwrap().unwrap().id;
    for name in ["Drafts", "Posts"] {
        let placement = Placement { workspace: Some(blog), ..Placement::default() };
        store.save_placed(playbook(name, &[], &[]), None, placement).await.unwrap();
    }
    store
        .run(move |connection| {
            connection.execute(
                "INSERT INTO workflows (workspace, name, description, updated_at)
                 VALUES (?1, 'Launch', '', 0)",
                [i64::try_from(shop).unwrap()],
            )?;
            connection.execute(
                "INSERT INTO workflow_boxes (workspace, workflow, id, playbook, x, y)
                 VALUES (?1, 'Launch', 0, 'Posts', 0, 0)",
                [i64::try_from(shop).unwrap()],
            )
        })
        .await
        .unwrap();
    assert!(store.remove_workspace(blog).await.unwrap());
    assert_eq!(store.playbook("Drafts").await.unwrap(), None);
    assert_eq!(held(&store, "Posts").await.workspace, None);
}

#[tokio::test]
async fn save_over_hidden_takes_the_name_of_a_playbook_from_carpathian() {
    let store = Store::in_memory().unwrap();
    let sent = Sent { level: "red-team".into(), item: playbook("Recon", &[], &[]) };
    store.keep_carpathian(vec![sent], Vec::new()).await.unwrap();
    let mine = || PlaybookSpec { instructions: "Mine.".into(), ..playbook("Recon", &[], &[]) };
    let refused = store.save_playbook_over(mine(), None, Vec::new(), Placement::default()).await;
    assert_eq!(refused.unwrap(), PlaybookSave::NameTaken);
    let placement = Placement { over_hidden: true, ..Placement::default() };
    let saved = store.save_placed(mine(), None, placement).await.unwrap();
    assert_eq!((saved.playbook.instructions.as_str(), saved.carpathian_level), ("Mine.", None));
}

#[tokio::test]
async fn save_over_hidden_never_takes_the_name_of_the_persons_own_playbook() {
    let store = Store::in_memory().unwrap();
    let placement = Placement { over_hidden: true, ..Placement::default() };
    let saved = store.save_playbook_over(playbook("Writer", &[], &[]), None, Vec::new(), placement);
    assert_eq!(saved.await.unwrap(), PlaybookSave::NameTaken);
    assert_eq!(held(&store, "Writer").await.playbook.category, "Writing");
}
