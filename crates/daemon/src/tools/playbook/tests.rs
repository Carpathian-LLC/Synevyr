use serde_json::{Value, json};
use synevyr_protocol::methods::{MadeIn, PlayKind, PlaybookSpec};

use super::PlaybookTool;
use crate::account::Account;
use crate::fixtures::signed_out_account;
use crate::state::{Placement, Store};
use crate::tools::{Builtin, Calling, Registry, Tool};

/// A registry working in its own folder, a store, a signed-out person, and two workspaces.
struct Setup {
    _folder: tempfile::TempDir,
    registry: Registry,
    store: Store,
    account: Account,
    atlas: u64,
    other: u64,
}

async fn setup() -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let registry = Registry::working_in(folder.path());
    let store = Store::in_memory().unwrap();
    let account = signed_out_account().unwrap();
    let mut ids = Vec::new();
    for name in ["Atlas", "Other"] {
        ids.push(registry.workspaces().create(&store, name, "").await.unwrap().unwrap().0.id);
    }
    Setup { _folder: folder, registry, store, account, atlas: ids[0], other: ids[1] }
}

/// What `tool` returns for `arguments` in a chat that works in `workspace`.
async fn called(
    set: &Setup,
    tool: PlaybookTool,
    workspace: Option<u64>,
    arguments: &Value,
) -> Result<Value, String> {
    let made_in = MadeIn::Chat(Some("c-1".into()));
    let at =
        Calling { store: &set.store, account: &set.account, playbook: None, workspace, made_in };
    let tool = Tool::Builtin(Builtin::Playbook(tool));
    let output = set.registry.run(&at, tool, arguments).await?;
    Ok(serde_json::from_str(&output).unwrap())
}

fn port_testing() -> Value {
    json!({
        "name": "Port Testing",
        "description": "Checks which ports answer.",
        "instructions": "Work only on the hosts in scope.",
        "plays": [
            { "name": "Enumerate ports", "kind": "model", "instructions": "List open ports." },
            { "name": "Wait for my OK", "kind": "approval" }
        ]
    })
}

/// A playbook called `name` saved in the Playbook Library.
async fn in_library(store: &Store, name: &str) {
    let spec = PlaybookSpec {
        name: name.into(),
        description: String::new(),
        category: String::new(),
        instructions: "Write plainly.".into(),
        skills: Vec::new(),
        tools: Vec::new(),
        preauthorized: Vec::new(),
        model: None,
        plays: Vec::new(),
    };
    store.save_playbook_over(spec, None, Vec::new(), Placement::default()).await.unwrap();
}

#[tokio::test]
async fn playbook_create_saves_it_with_its_plays_in_the_chats_workspace() {
    let set = setup().await;
    let made = called(&set, PlaybookTool::Create, Some(set.atlas), &port_testing()).await;
    assert_eq!(made.unwrap()["created"], "Port Testing");
    let saved = set.store.playbook("Port Testing").await.unwrap().unwrap();
    assert_eq!(saved.workspace, Some(set.atlas));
    let kinds: Vec<PlayKind> = saved.playbook.plays.iter().map(|play| play.kind).collect();
    assert_eq!(kinds, [PlayKind::Model, PlayKind::Approval]);
    assert_eq!(saved.playbook.instructions, "Work only on the hosts in scope.");
}

#[tokio::test]
async fn playbook_create_without_a_workspace_saves_nothing() {
    let set = setup().await;
    let refused = called(&set, PlaybookTool::Create, None, &port_testing()).await.unwrap_err();
    assert!(refused.contains("workspace"), "{refused}");
    assert!(set.store.playbook("Port Testing").await.unwrap().is_none());
}

#[tokio::test]
async fn playbook_create_with_a_tool_that_isnt_there_is_refused_as_a_persons_save_is() {
    let set = setup().await;
    let mut playbook = port_testing();
    playbook["tools"] = json!(["port.scan"]);
    let refused = called(&set, PlaybookTool::Create, Some(set.atlas), &playbook).await;
    assert!(refused.unwrap_err().contains("port.scan"));
    assert!(set.store.playbook("Port Testing").await.unwrap().is_none());
}

#[tokio::test]
async fn playbook_edit_replaces_what_it_names_and_keeps_the_rest() {
    let set = setup().await;
    called(&set, PlaybookTool::Create, Some(set.atlas), &port_testing()).await.unwrap();
    let plays = json!([{ "name": "Read ports", "kind": "model", "instructions": "Read them." }]);
    let edit = json!({ "name": "Port Testing", "plays": plays });
    called(&set, PlaybookTool::Edit, Some(set.atlas), &edit).await.unwrap();
    let saved = set.store.playbook("Port Testing").await.unwrap().unwrap();
    let names: Vec<&str> = saved.playbook.plays.iter().map(|play| play.name.as_str()).collect();
    assert_eq!(names, ["Read ports"]);
    assert_eq!(saved.playbook.description, "Checks which ports answer.");
    assert_eq!(saved.workspace, Some(set.atlas));
}

#[tokio::test]
async fn playbook_edit_of_a_library_playbook_changes_nothing() {
    let set = setup().await;
    in_library(&set.store, "Report Writing").await;
    let edit = json!({ "name": "Report Writing", "instructions": "Shout." });
    let refused = called(&set, PlaybookTool::Edit, Some(set.atlas), &edit).await.unwrap_err();
    assert!(refused.contains("Playbook Library"), "{refused}");
    let saved = set.store.playbook("Report Writing").await.unwrap().unwrap();
    assert_eq!(saved.playbook.instructions, "Write plainly.");
}

#[tokio::test]
async fn playbook_list_shows_this_workspace_and_the_library_but_no_other_workspace() {
    let set = setup().await;
    in_library(&set.store, "Report Writing").await;
    called(&set, PlaybookTool::Create, Some(set.atlas), &port_testing()).await.unwrap();
    let mut elsewhere = port_testing();
    elsewhere["name"] = json!("Other Ports");
    called(&set, PlaybookTool::Create, Some(set.other), &elsewhere).await.unwrap();
    let listed = called(&set, PlaybookTool::List, Some(set.atlas), &json!({})).await.unwrap();
    let rows: Vec<(String, String)> = listed["playbooks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["name"].as_str().unwrap().into(), row["in"].as_str().unwrap().into()))
        .collect();
    let row = |name: &str, at: &str| (name.to_owned(), at.to_owned());
    assert!(rows.contains(&row("Port Testing", "workspace")), "{rows:?}");
    assert!(rows.contains(&row("Report Writing", "Playbook Library")), "{rows:?}");
    assert!(!rows.iter().any(|(name, _)| name == "Other Ports"), "{rows:?}");
}

#[tokio::test]
async fn playbook_read_returns_its_instructions_and_plays() {
    let set = setup().await;
    called(&set, PlaybookTool::Create, Some(set.atlas), &port_testing()).await.unwrap();
    let read = json!({ "name": "Port Testing" });
    let found = called(&set, PlaybookTool::Read, Some(set.atlas), &read).await.unwrap();
    assert_eq!(found["instructions"], "Work only on the hosts in scope.");
    assert_eq!(found["plays"][0]["name"], "Enumerate ports");
    assert_eq!(found["plays"][1]["kind"], "approval");
}

#[tokio::test]
async fn playbook_read_of_another_workspaces_playbook_is_not_found() {
    let set = setup().await;
    called(&set, PlaybookTool::Create, Some(set.other), &port_testing()).await.unwrap();
    let read = json!({ "name": "Port Testing" });
    let refused = called(&set, PlaybookTool::Read, Some(set.atlas), &read).await.unwrap_err();
    assert!(refused.contains("No playbook is called Port Testing"), "{refused}");
}
