use crate::state::{Removal, Store};

#[tokio::test]
async fn playbook_workspace_gives_each_playbook_its_own_number_and_keeps_it() {
    let store = Store::in_memory().unwrap();
    let writer = store.playbook_workspace("Writer").await.unwrap().unwrap();
    let researcher = store.playbook_workspace("Researcher").await.unwrap().unwrap();
    assert_ne!(writer, researcher);
    assert_eq!(store.playbook_workspace("Writer").await.unwrap(), Some(writer));
}

#[tokio::test]
async fn playbook_workspace_of_no_playbook_is_none_and_numbers_nothing() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.playbook_workspace("Poet").await.unwrap(), None);
    assert_eq!(store.playbook_workspace("writer").await.unwrap(), None);
}

#[tokio::test]
async fn playbook_workspace_follows_a_rename() {
    let store = Store::in_memory().unwrap();
    let number = store.playbook_workspace("Writer").await.unwrap();
    let mut spec = store.playbook("Writer").await.unwrap().unwrap().playbook;
    spec.name = "Editor".into();
    store.save_playbook_over(spec, Some("Writer".into()), vec![]).await.unwrap();
    assert_eq!(store.playbook_workspace("Editor").await.unwrap(), number);
}

#[tokio::test]
async fn playbook_workspace_of_a_removed_then_recreated_playbook_is_a_new_number() {
    let store = Store::in_memory().unwrap();
    let before = store.playbook_workspace("Writer").await.unwrap().unwrap();
    let spec = store.playbook("Writer").await.unwrap().unwrap().playbook;
    assert_eq!(store.remove_playbook("Writer").await.unwrap(), Removal::Removed);
    store.save_playbook_over(spec, None, vec![]).await.unwrap();
    let after = store.playbook_workspace("Writer").await.unwrap().unwrap();
    assert!(after > before, "{after} reused {before}");
}

#[tokio::test]
async fn playbook_workspaces_numbers_every_playbook_by_name() {
    let store = Store::in_memory().unwrap();
    let writer = store.playbook_workspace("Writer").await.unwrap().unwrap();
    let every = store.playbook_workspaces().await.unwrap().playbooks;
    let names: Vec<&str> = every.iter().map(|(name, _)| name.as_str()).collect();
    let playbooks = store.playbooks().await.unwrap();
    let expected: Vec<&str> = playbooks.iter().map(|info| info.playbook.name.as_str()).collect();
    assert_eq!(names, expected);
    assert!(every.contains(&("Writer".to_owned(), writer)));
    let mut numbers: Vec<u64> = every.iter().map(|(_, number)| *number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), every.len());
}

#[tokio::test]
async fn playbook_workspaces_highest_counts_removed_numbers_and_stays_below_later_ones() {
    let store = Store::in_memory().unwrap();
    let writer = store.playbook_workspace("Writer").await.unwrap().unwrap();
    assert_eq!(store.remove_playbook("Writer").await.unwrap(), Removal::Removed);
    let numbered = store.playbook_workspaces().await.unwrap();
    assert!(numbered.highest >= writer);
    assert!(numbered.playbooks.iter().all(|(_, number)| *number <= numbered.highest));
    let spec = store.playbook("Researcher").await.unwrap().unwrap().playbook;
    let copy = synevyr_protocol::methods::PlaybookSpec { name: "Copy".into(), ..spec };
    store.save_playbook_over(copy, None, vec![]).await.unwrap();
    let later = store.playbook_workspace("Copy").await.unwrap().unwrap();
    assert!(later > numbered.highest);
}

#[tokio::test]
async fn playbook_workspaces_asked_again_gives_no_number_away() {
    let store = Store::in_memory().unwrap();
    let first = store.playbook_workspaces().await.unwrap();
    store.playbook_workspace("Writer").await.unwrap();
    assert_eq!(store.playbook_workspaces().await.unwrap(), first);
    let count = u64::try_from(first.playbooks.len()).unwrap();
    assert_eq!(first.highest, count);
}

#[tokio::test]
async fn playbook_workspaces_of_a_store_that_never_gave_one_is_highest_zero() {
    let store = Store::in_memory().unwrap();
    for info in store.playbooks().await.unwrap() {
        store.remove_playbook(&info.playbook.name).await.unwrap();
    }
    let numbered = store.playbook_workspaces().await.unwrap();
    assert_eq!((numbered.playbooks.len(), numbered.highest), (0, 0));
}
