use serde_json::json;
use synevyr_protocol::methods::Grade;

use super::{IntegrationRow, ServerRow, ToolRow};
use crate::fixtures::playbook;
use crate::state::{Placement, PlaybookSave, Removal, Store};

fn tool(name: &str) -> ToolRow {
    ToolRow {
        name: name.into(),
        description: format!("Does {name}."),
        input_schema: json!({"type": "object", "properties": {name: {"type": "string"}}}),
    }
}

fn files(tools: &[&str]) -> IntegrationRow {
    IntegrationRow {
        name: "files".into(),
        server: ServerRow::Stdio {
            command: "/usr/local/bin/files-server".into(),
            args: vec!["--root".into(), "/srv".into()],
            env: vec!["FILES_TOKEN".into()],
        },
        tools: tools.iter().map(|name| tool(name)).collect(),
        last_error: None,
    }
}

fn docs() -> IntegrationRow {
    IntegrationRow {
        name: "docs".into(),
        server: ServerRow::Http { host: "mcp.example.com".into() },
        tools: vec![tool("search")],
        last_error: None,
    }
}

/// An integration stored before Synevyr built in `time.now`, whose tool `now` now shares the
/// built-in's name.
fn time() -> IntegrationRow {
    IntegrationRow {
        name: "time".into(),
        server: ServerRow::Http { host: "clock.example.com".into() },
        tools: vec![tool("now"), tool("zone")],
        last_error: None,
    }
}

#[tokio::test]
async fn integrations_inserted_read_back_by_name_with_their_servers_and_tools() {
    let store = Store::in_memory().unwrap();
    assert!(store.insert_integration(files(&["write", "read"])).await.unwrap());
    assert!(store.insert_integration(docs()).await.unwrap());
    let rows = store.integrations().await.unwrap();
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["docs", "files"]);
    assert_eq!(rows[1], files(&["read", "write"]));
    assert_eq!(store.integration("docs").await.unwrap(), Some(docs()));
    assert_eq!(store.integration("mail").await.unwrap(), None);
}

#[tokio::test]
async fn insert_integration_under_a_taken_name_changes_nothing() {
    let store = Store::in_memory().unwrap();
    assert!(store.insert_integration(files(&["read"])).await.unwrap());
    let mut again = docs();
    again.name = "files".into();
    assert!(!store.insert_integration(again).await.unwrap());
    assert_eq!(store.integration("files").await.unwrap(), Some(files(&["read"])));
}

#[tokio::test]
async fn replace_integration_tools_drops_vanished_tools_grades_and_clears_the_error() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read", "write"])).await.unwrap();
    store.set_tool_grade("files.read", Some(Grade::G1)).await.unwrap();
    store.set_tool_grade("files.write", Some(Grade::G2)).await.unwrap();
    store.set_integration_error("files", Some("it stopped".into())).await.unwrap();
    let replaced = store.replace_integration_tools("files", vec![tool("read"), tool("list")]);
    assert!(replaced.await.unwrap());
    assert_eq!(store.integration("files").await.unwrap(), Some(files(&["list", "read"])));
    let grades = store.tool_grades().await.unwrap();
    assert_eq!(grades.get("files.read"), Some(&Grade::G1));
    assert_eq!(grades.get("files.write"), None);
    assert!(!store.replace_integration_tools("mail", Vec::new()).await.unwrap());
}

/// A tool that comes back later, from this integration or another of its name, starts off
/// Auto, as it starts at G3.
#[tokio::test]
async fn replace_integration_tools_takes_vanished_tools_off_auto_and_keeps_the_rest() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read", "write"])).await.unwrap();
    store.insert_integration(time()).await.unwrap();
    for tool in ["files.read", "files.write", "time.now"] {
        store.set_tool_auto(tool, true).await.unwrap();
    }
    assert!(store.replace_integration_tools("files", vec![tool("read")]).await.unwrap());
    assert!(store.replace_integration_tools("time", vec![tool("zone")]).await.unwrap());
    let auto = store.auto_tools().await.unwrap();
    assert_eq!(auto, ["files.read".to_owned(), "time.now".to_owned()].into());
}

#[tokio::test]
async fn remove_integration_takes_its_tools_off_auto_and_no_other() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read"])).await.unwrap();
    store.insert_integration(docs()).await.unwrap();
    store.insert_integration(time()).await.unwrap();
    for tool in ["files.read", "docs.search", "web.fetch", "time.now"] {
        store.set_tool_auto(tool, true).await.unwrap();
    }
    assert_eq!(store.remove_integration("files").await.unwrap(), Removal::Removed);
    assert_eq!(store.remove_integration("time").await.unwrap(), Removal::Removed);
    let auto = store.auto_tools().await.unwrap();
    assert_eq!(auto, ["docs.search", "time.now", "web.fetch"].map(str::to_owned).into());
}

#[tokio::test]
async fn replace_integration_tools_dropping_a_tool_named_like_a_builtin_keeps_the_builtins_grade() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(time()).await.unwrap();
    store.set_tool_grade("time.now", Some(Grade::G2)).await.unwrap();
    assert!(store.replace_integration_tools("time", vec![tool("zone")]).await.unwrap());
    assert_eq!(store.tool_grades().await.unwrap().get("time.now"), Some(&Grade::G2));
}

#[tokio::test]
async fn set_integration_error_is_kept_until_cleared() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(docs()).await.unwrap();
    store.set_integration_error("docs", Some("unreachable".into())).await.unwrap();
    let error = store.integration("docs").await.unwrap().unwrap().last_error;
    assert_eq!(error.as_deref(), Some("unreachable"));
    store.set_integration_error("docs", None).await.unwrap();
    assert_eq!(store.integration("docs").await.unwrap(), Some(docs()));
}

#[tokio::test]
async fn remove_integration_deletes_its_tools_and_their_grades_and_nothing_else() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read"])).await.unwrap();
    store.insert_integration(docs()).await.unwrap();
    store.set_tool_grade("files.read", Some(Grade::G1)).await.unwrap();
    store.set_tool_grade("docs.search", Some(Grade::G2)).await.unwrap();
    store.set_tool_grade("web.fetch", Some(Grade::G3)).await.unwrap();
    assert_eq!(store.remove_integration("files").await.unwrap(), Removal::Removed);
    assert_eq!(store.remove_integration("files").await.unwrap(), Removal::NotFound);
    assert_eq!(store.integration("files").await.unwrap(), None);
    let grades = store.tool_grades().await.unwrap();
    assert_eq!(grades.get("files.read"), None);
    assert_eq!(grades.get("docs.search"), Some(&Grade::G2));
    assert_eq!(grades.get("web.fetch"), Some(&Grade::G3));
    assert!(store.insert_integration(files(&["read"])).await.unwrap());
}

#[tokio::test]
async fn remove_integration_whose_tool_a_playbook_offers_keeps_it_and_names_each_playbook() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read", "write"])).await.unwrap();
    store.insert_integration(docs()).await.unwrap();
    let saves = [
        playbook("Reader", &["web.fetch", "files.read"], &[]),
        playbook("Auditor", &["files.write", "files.read"], &["files.write"]),
        playbook("Searcher", &["docs.search"], &[]),
    ];
    for spec in saves {
        store.save_playbook(spec, None).await.unwrap();
    }
    let removal = store.remove_integration("files").await.unwrap();
    assert_eq!(removal, Removal::InUse(vec!["Auditor".into(), "Reader".into()]));
    assert_eq!(store.integration("files").await.unwrap(), Some(files(&["read", "write"])));
    store.forget_integration("files").await.unwrap();
    assert_eq!(store.integration("files").await.unwrap(), None);
    let playbooks = store.playbooks().await.unwrap();
    assert!(playbooks.iter().any(|info| info.playbook.tools.contains(&"files.read".to_owned())));
}

#[tokio::test]
async fn remove_integration_holding_a_tool_named_like_a_builtin_keeps_the_builtins_grade() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(time()).await.unwrap();
    store.set_tool_grade("time.now", Some(Grade::G2)).await.unwrap();
    store.set_tool_grade("time.zone", Some(Grade::G1)).await.unwrap();
    store.save_playbook(playbook("Clock", &["time.now"], &[]), None).await.unwrap();
    assert_eq!(store.remove_integration("time").await.unwrap(), Removal::Removed);
    let grades = store.tool_grades().await.unwrap();
    assert_eq!(grades.get("time.now"), Some(&Grade::G2));
    assert_eq!(grades.get("time.zone"), None);
}

#[tokio::test]
async fn remove_integration_holding_a_tool_named_like_a_builtin_counts_only_its_own_tools() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(time()).await.unwrap();
    store.save_playbook(playbook("Clock", &["time.now"], &[]), None).await.unwrap();
    store.save_playbook(playbook("Zones", &["time.zone"], &[]), None).await.unwrap();
    let removal = store.remove_integration("time").await.unwrap();
    assert_eq!(removal, Removal::InUse(vec!["Zones".into()]));
}

#[tokio::test]
async fn remove_integration_counts_only_the_tools_it_offers_now() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read"])).await.unwrap();
    store.save_playbook(playbook("Reader", &["files.read"], &[]), None).await.unwrap();
    store.replace_integration_tools("files", vec![tool("list")]).await.unwrap();
    assert_eq!(store.remove_integration("files").await.unwrap(), Removal::Removed);
    let mut web = docs();
    web.name = "web".into();
    store.insert_integration(web).await.unwrap();
    assert_eq!(store.remove_integration("web").await.unwrap(), Removal::Removed);
}

/// An integration removed after `playbook.save` found its tool, and before the store wrote the
/// playbook.
#[tokio::test]
async fn save_playbook_over_offering_a_tool_of_an_integration_removed_meanwhile_changes_nothing() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read"])).await.unwrap();
    assert_eq!(store.remove_integration("files").await.unwrap(), Removal::Removed);
    let spec = playbook("Reader", &["time.now", "files.read"], &[]);
    let integrated = vec!["files.read".into()];
    let saved = store.save_playbook_over(spec, None, integrated, Placement::default()).await;
    assert_eq!(saved.unwrap(), PlaybookSave::NoTool("files.read".into()));
    assert_eq!(store.playbook("Reader").await.unwrap(), None);
}

#[tokio::test]
async fn save_playbook_over_offering_a_tool_its_integration_still_offers_saves() {
    let store = Store::in_memory().unwrap();
    store.insert_integration(files(&["read"])).await.unwrap();
    let spec = playbook("Reader", &["files.read"], &[]);
    let integrated = vec!["files.read".into()];
    let saved = store.save_playbook_over(spec, None, integrated, Placement::default()).await;
    let saved = saved.unwrap();
    assert!(matches!(saved, PlaybookSave::Saved(_)), "{saved:?}");
}
