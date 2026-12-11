use std::collections::HashMap;

use serde_json::{Value, json};
use synevyr_protocol::methods::{Grade, ListMemoriesParams, MadeIn};
use synevyr_testkit::{FakeSite, Page};

use super::{Builtin, Calling, Registry, Tool};
use crate::fixtures::signed_out_account;
use crate::state::{Store, ToolRow};
use crate::tools::named;

const PAGE: &str = "<html><head><title>Kyiv</title></head><body><p>The capital.</p></body></html>";

/// What `registry` returns for a call of `tool` in a signed-out person's chat that works in
/// the workspace `workspace`.
async fn ran_in(
    registry: &Registry,
    store: &Store,
    tool: Tool,
    arguments: &Value,
    workspace: Option<u64>,
) -> Result<String, String> {
    let account = signed_out_account().unwrap();
    let made_in = MadeIn::Chat(None);
    let at = Calling { store, account: &account, playbook: None, workspace, made_in };
    registry.run(&at, tool, arguments).await
}

/// A workspace named `name` made through `registry`, by its id.
async fn made(registry: &Registry, store: &Store, name: &str) -> u64 {
    registry.workspaces().create(store, name, "").await.unwrap().unwrap().0.id
}

/// A registry with the `docs` integration's `search` tool in place.
fn with_docs() -> Registry {
    let registry = Registry::default();
    let search = ToolRow {
        name: "search".into(),
        description: "Searches the docs.".into(),
        input_schema: json!({ "type": "object" }),
    };
    drop(registry.integrated().install("docs", named("docs", &[search]).unwrap(), None));
    registry
}

fn docs_search(registry: &Registry) -> Tool {
    registry.find("docs.search").unwrap()
}

#[test]
fn find_takes_the_name_clients_use_and_the_name_a_model_calls() {
    let registry = Registry::default();
    assert_eq!(registry.find("web.fetch"), Some(Tool::Builtin(Builtin::WebFetch)));
    assert_eq!(registry.find("web_fetch"), Some(Tool::Builtin(Builtin::WebFetch)));
    assert_eq!(registry.find("files.delete"), None);
}

#[test]
fn find_takes_an_integrations_tool_by_either_name() {
    let registry = with_docs();
    let Some(Tool::Integrated(found)) = registry.find("docs_search") else {
        panic!("docs_search wasn't found as an integration's tool");
    };
    assert_eq!((found.name.as_str(), found.integration.as_str()), ("docs.search", "docs"));
    assert_eq!(registry.find("docs.search"), Some(Tool::Integrated(found)));
}

#[test]
fn specs_offer_an_integrations_tools_after_the_built_in_ones() {
    let specs = with_docs().specs();
    let last = specs.last().unwrap();
    assert_eq!(
        (last.name.as_str(), last.description.as_str()),
        ("docs_search", "Searches the docs.")
    );
}

#[test]
fn graded_of_an_integrations_tool_is_g3_until_set_and_never_below_g1() {
    let registry = with_docs();
    let search = docs_search(&registry);
    assert_eq!(search.graded(&HashMap::new()), Grade::G3);
    let set = |grade| HashMap::from([("docs.search".to_owned(), grade)]);
    assert_eq!(search.graded(&set(Grade::G2)), Grade::G2);
    assert_eq!(search.graded(&set(Grade::G0)), Grade::G1);
}

#[tokio::test]
async fn infos_show_an_integrations_tool_with_its_integration_at_g3_above_a_g1_floor() {
    let store = Store::in_memory().unwrap();
    let infos = with_docs().infos(&store).await.unwrap();
    let last = infos.last().unwrap();
    assert_eq!(
        (last.name.as_str(), last.grade, last.floor, last.integration.as_deref()),
        ("docs.search", Grade::G3, Grade::G1, Some("docs"))
    );
    let built_in = infos.iter().filter(|info| info.integration.is_none()).count();
    assert_eq!(built_in, Builtin::all().len());
}

#[test]
fn info_of_a_built_in_tool_names_no_integration() {
    let info = Tool::Builtin(Builtin::TimeNow).info(Grade::G0, false);
    assert_eq!((info.name.as_str(), info.integration), ("time.now", None));
}

#[tokio::test]
async fn infos_show_auto_on_each_tool_set_to_it_alone_and_keep_its_grade() {
    let store = Store::in_memory().unwrap();
    store.set_tool_grade("web.fetch", Some(Grade::G3)).await.unwrap();
    store.set_tool_auto("web.fetch", true).await.unwrap();
    let infos = Registry::default().infos(&store).await.unwrap();
    let auto: Vec<(&str, Grade)> = infos
        .iter()
        .filter(|info| info.auto)
        .map(|info| (info.name.as_str(), info.grade))
        .collect();
    assert_eq!(auto, [("web.fetch", Grade::G3)]);
}

#[test]
fn specs_offer_every_tool_by_its_model_name_with_its_schema() {
    let specs = Registry::default().specs();
    let names: Vec<String> = specs.iter().map(|spec| spec.name.clone()).collect();
    let expected: Vec<String> = Builtin::all().into_iter().map(Builtin::model_name).collect();
    assert_eq!(names, expected);
    assert!(specs.iter().all(|spec| spec.input_schema["type"] == "object"));
}

#[test]
fn graded_is_the_raised_grade_and_never_below_the_floor() {
    let raised =
        HashMap::from([("time.now".to_owned(), Grade::G3), ("web.fetch".to_owned(), Grade::G1)]);
    assert_eq!(Tool::Builtin(Builtin::TimeNow).graded(&raised), Grade::G3);
    assert_eq!(Tool::Builtin(Builtin::WebFetch).graded(&raised), Grade::G2);
    assert_eq!(Tool::Builtin(Builtin::MathCalculate).graded(&raised), Grade::G0);
}

#[tokio::test]
async fn infos_show_each_tool_at_its_raised_grade_beside_its_floor() {
    let store = Store::in_memory().unwrap();
    store.set_tool_grade("math.calculate", Some(Grade::G2)).await.unwrap();
    let infos = Registry::default().infos(&store).await.unwrap();
    let math = infos.iter().find(|info| info.name == "math.calculate").unwrap();
    assert_eq!((math.grade, math.floor), (Grade::G2, Grade::G0));
}

#[tokio::test]
async fn run_of_web_fetch_returns_the_pages_title_and_text() {
    let site = FakeSite::start(vec![("/", Page::ok("text/html", PAGE))]).await.unwrap();
    let store = Store::in_memory().unwrap();
    let arguments = json!({ "url": site.url("/") });
    let fetch = Tool::Builtin(Builtin::WebFetch);
    let fetched = ran_in(&Registry::allowing_loopback(), &store, fetch, &arguments, None).await;
    let page: Value = serde_json::from_str(&fetched.unwrap()).unwrap();
    assert_eq!((&page["title"], &page["status"]), (&json!("Kyiv"), &json!(200)));
    assert!(page["text"].as_str().unwrap().contains("The capital."), "{page}");
}

#[tokio::test]
async fn run_of_web_fetch_to_this_machine_by_default_is_refused_and_says_why() {
    let site = FakeSite::start(vec![("/", Page::ok("text/html", PAGE))]).await.unwrap();
    let store = Store::in_memory().unwrap();
    let arguments = json!({ "url": site.url("/") });
    let fetch = Tool::Builtin(Builtin::WebFetch);
    let refused = ran_in(&Registry::default(), &store, fetch, &arguments, None).await;
    let why = refused.unwrap_err();
    assert!(why.contains("a loopback address on this machine"), "{why}");
    assert!(site.visits().is_empty(), "the fetch reached the site");
}

#[tokio::test]
async fn run_of_memory_suggest_without_a_workspace_suggests_a_platform_memory() {
    let store = Store::in_memory().unwrap();
    let suggest = Tool::Builtin(Builtin::MemorySuggest);
    let draft = json!({ "text": "Readers are engineers." });
    ran_in(&Registry::default(), &store, suggest, &draft, None).await.unwrap();
    let saved = store.memories(ListMemoriesParams::default()).await.unwrap();
    assert_eq!(saved.iter().map(|memory| memory.workspace).collect::<Vec<_>>(), [None]);
}

#[tokio::test]
async fn run_of_memory_suggest_in_a_workspace_saves_it_for_that_workspace() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Registry::working_in(folder.path());
    let store = Store::in_memory().unwrap();
    let site = made(&registry, &store, "Site").await;
    let suggest = Tool::Builtin(Builtin::MemorySuggest);
    let draft = json!({ "text": "Readers are engineers." });
    ran_in(&registry, &store, suggest, &draft, Some(site)).await.unwrap();
    let saved = store.memories(ListMemoriesParams::default()).await.unwrap();
    assert_eq!(saved.iter().map(|memory| memory.workspace).collect::<Vec<_>>(), [Some(site)]);
}

#[tokio::test]
async fn run_of_a_workspace_tool_works_in_the_chats_own_workspace() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Registry::working_in(folder.path());
    let store = Store::in_memory().unwrap();
    let (site, shop) =
        (made(&registry, &store, "Site").await, made(&registry, &store, "Shop").await);
    let (write, read) =
        (registry.find("workspace_write").unwrap(), registry.find("workspace_read").unwrap());
    let note = |text: &str| json!({ "path": "notes/note.txt", "text": text });
    ran_in(&registry, &store, write.clone(), &note("site"), Some(site)).await.unwrap();
    ran_in(&registry, &store, write, &note("shop"), Some(shop)).await.unwrap();
    let path = json!({ "path": "notes/note.txt" });
    let in_site = ran_in(&registry, &store, read.clone(), &path, Some(site)).await.unwrap();
    let in_shop = ran_in(&registry, &store, read, &path, Some(shop)).await.unwrap();
    let text = |read: &str| serde_json::from_str::<Value>(read).unwrap()["text"].clone();
    assert_eq!((text(&in_site), text(&in_shop)), (json!("site"), json!("shop")));
    assert!(folder.path().join(format!("{site}/notes/note.txt")).is_file());
}

#[tokio::test]
async fn run_of_a_workspace_tool_without_a_workspace_or_with_a_removed_one_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Registry::working_in(folder.path());
    let store = Store::in_memory().unwrap();
    let list = registry.find("workspace_list").unwrap();
    let none = ran_in(&registry, &store, list.clone(), &json!({}), None).await.unwrap_err();
    assert!(none.contains("no workspace"), "{none}");
    let site = made(&registry, &store, "Site").await;
    registry.workspaces().remove(&store, site).await.unwrap();
    let removed = ran_in(&registry, &store, list, &json!({}), Some(site)).await.unwrap_err();
    assert!(removed.contains("was removed"), "{removed}");
}

#[tokio::test]
async fn run_of_code_run_runs_python_in_the_workspace_and_returns_what_it_printed() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Registry::working_in(folder.path());
    let store = Store::in_memory().unwrap();
    let site = Some(made(&registry, &store, "Site").await);
    let code = json!({ "code": "open('sum.txt', 'w').write(str(6 * 7)); print('wrote')" });
    let code_run = Tool::Builtin(Builtin::CodeRun);
    let output = ran_in(&registry, &store, code_run, &code, site).await.unwrap();
    let output: Value = serde_json::from_str(&output).unwrap();
    let ending = (&output["ending"], &output["stdout"]);
    assert_eq!(ending, (&json!("exited"), &json!("wrote\n")), "{output}");
    let read = registry.find("workspace.read").unwrap();
    let sum = ran_in(&registry, &store, read, &json!({ "path": "sum.txt" }), site).await.unwrap();
    assert!(sum.contains("\"text\":\"42\""), "{sum}");
}
