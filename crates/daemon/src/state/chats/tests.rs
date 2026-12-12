use synevyr_protocol::methods::{ChatMessage, Role};

use super::ChatRecord;
use crate::state::Store;

fn said(role: Role, content: &str) -> ChatMessage {
    ChatMessage { role, content: content.into(), echo: None }
}

async fn workspace(store: &Store, name: &str) -> u64 {
    store.create_workspace(name, "").await.unwrap().unwrap().id
}

async fn save(store: &Store, id: &str, workspace: u64, messages: &[ChatMessage]) {
    let record = ChatRecord { id, workspace, model: "fake/one", playbook: None, messages };
    store.save_chat(record).await.unwrap();
}

#[tokio::test]
async fn save_chat_then_chat_gives_back_every_message_under_its_first_line() {
    let store = Store::in_memory().unwrap();
    let home = workspace(&store, "Home").await;
    let messages = [said(Role::User, "Plan my week\nwith detail"), said(Role::Assistant, "Sure.")];
    save(&store, "c1", home, &messages).await;
    let chat = store.chat("c1").await.unwrap().unwrap();
    assert_eq!(chat.summary.title, "Plan my week");
    assert_eq!(chat.summary.model, "fake/one");
    assert_eq!(chat.messages, messages);
}

#[tokio::test]
async fn save_chat_again_replaces_its_messages_and_keeps_its_title() {
    let store = Store::in_memory().unwrap();
    let home = workspace(&store, "Home").await;
    save(&store, "c1", home, &[said(Role::User, "First")]).await;
    let longer =
        [said(Role::User, "First"), said(Role::Assistant, "One"), said(Role::User, "Next")];
    save(&store, "c1", home, &longer).await;
    let chat = store.chat("c1").await.unwrap().unwrap();
    assert_eq!((chat.summary.title.as_str(), chat.messages.len()), ("First", 3));
    assert_eq!(store.chats(home).await.unwrap().len(), 1);
}

#[tokio::test]
async fn chats_lists_only_that_workspace_and_go_with_it() {
    let store = Store::in_memory().unwrap();
    let (home, work) = (workspace(&store, "Home").await, workspace(&store, "Work").await);
    save(&store, "h", home, &[said(Role::User, "Home chat")]).await;
    save(&store, "w", work, &[said(Role::User, "Work chat")]).await;
    let listed: Vec<String> = store.chats(home).await.unwrap().into_iter().map(|c| c.id).collect();
    assert_eq!(listed, ["h"]);
    store.remove_workspace(work).await.unwrap();
    assert_eq!(store.chat("w").await.unwrap(), None);
}

#[tokio::test]
async fn delete_chat_says_whether_there_was_one() {
    let store = Store::in_memory().unwrap();
    let home = workspace(&store, "Home").await;
    save(&store, "c1", home, &[said(Role::User, "Hi")]).await;
    assert!(store.delete_chat("c1").await.unwrap());
    assert!(!store.delete_chat("c1").await.unwrap());
    assert_eq!(store.chats(home).await.unwrap(), []);
}
