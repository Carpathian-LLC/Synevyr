use std::sync::Arc;

use serde_json::{Value, json};
use synevyr_testkit::{CRASH_LINE, fake_server_command, serve_fake_mcp_if_asked};

use super::{Conflict, Connection, Integrated, IntegratedTool, MAX_OUTPUT_CHARS, named, outcome};
use crate::daemon_log::capture::Capture;
use crate::integration_secrets::{self, ServerSecrets};
use crate::integrations::{Content, McpServer, Scrubber, ToolResult};
use crate::secrets::{MemoryStore, Secret, SecretStore};
use crate::state::{IntegrationRow, ServerRow, Store, ToolRow};

/// The test a copy of this binary runs to become the fake server.
const ENTRY: &str = "tools::integrated::tests::fake_server_entry_without_scenario_returns";

/// A value the fake server writes to its error output when it crashes, kept as a secret.
const CRASH_SECRET: &str = "out of disk space";

/// The entry point of the fake server. In a normal run it returns at once and passes.
#[test]
fn fake_server_entry_without_scenario_returns() {
    serve_fake_mcp_if_asked();
}

fn row(name: &str) -> ToolRow {
    ToolRow {
        name: name.into(),
        description: String::new(),
        input_schema: json!({"type": "object"}),
    }
}

/// The integration `docs`, served by the fake server with `DISK_NOTE` set to
/// [`CRASH_SECRET`], stored and loaded, but not yet connected.
async fn docs(store: &Store) -> Integrated {
    let keychain: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let fake = fake_server_command(ENTRY).unwrap();
    let mut env: Vec<(String, Secret)> =
        fake.env.into_iter().map(|(name, value)| (name, Secret::new(value))).collect();
    env.push(("DISK_NOTE".to_owned(), Secret::new(CRASH_SECRET.into())));
    env.sort_by(|a, b| a.0.cmp(&b.0));
    let server = ServerRow::Stdio {
        command: fake.program.to_string_lossy().into_owned(),
        args: fake.args,
        env: env.iter().map(|(name, _)| name.clone()).collect(),
    };
    let tools = vec![row("crash"), row("echo")];
    let integration = IntegrationRow { name: "docs".into(), server, tools, last_error: None };
    assert!(store.insert_integration(integration).await.unwrap());
    let secrets = ServerSecrets { url: None, key: None, env };
    integration_secrets::store(&keychain, "docs", &secrets).await.unwrap();
    let integrated = Integrated::new(keychain);
    integrated.load(store).await.unwrap();
    integrated
}

async fn last_error(store: &Store) -> Option<String> {
    store.integration("docs").await.unwrap().unwrap().last_error
}

async fn held(integrated: &Integrated) -> bool {
    let slot = Arc::clone(&super::lock(&integrated.linked)["docs"].slot);
    slot.lock().await.is_some()
}

/// The client the docs integration holds now.
async fn client(integrated: &Integrated) -> Arc<Connection> {
    let slot = Arc::clone(&super::lock(&integrated.linked)["docs"].slot);
    Arc::clone(slot.lock().await.as_ref().unwrap())
}

fn result(content: Vec<Content>, is_error: bool, structured: Option<Value>) -> ToolResult {
    ToolResult { content, is_error, structured }
}

#[test]
fn named_calls_each_tool_integration_dot_tool_and_makes_its_model_name_safe() {
    let long = "x".repeat(80);
    let tools = named("docs", &[row("search"), row("read/file"), row(&long)]).unwrap();
    let names: Vec<(&str, &str)> =
        tools.iter().map(|tool| (tool.name.as_str(), tool.model_name.as_str())).collect();
    assert_eq!(names[..2], [("docs.search", "docs_search"), ("docs.read/file", "docs_read_file")]);
    assert_eq!(tools[2].model_name.len(), 64);
    assert_eq!((tools[1].remote.as_str(), tools[1].integration.as_str()), ("read/file", "docs"));
}

#[test]
fn named_of_a_tool_without_a_description_says_which_integration_offers_it() {
    let tools = named("docs", &[row("search")]).unwrap();
    assert_eq!(tools[0].description, "A tool from the docs integration.");
}

#[test]
fn named_of_a_tool_that_takes_a_builtin_tools_name_is_refused() {
    let refused = named("web", &[row("fetch")]).unwrap_err();
    assert_eq!(refused, Conflict::Builtin { tool: "web.fetch".into() });
}

#[test]
fn named_of_two_tools_that_share_a_model_name_is_refused_naming_both() {
    let refused = named("docs", &[row("read.file"), row("read_file")]).unwrap_err();
    let twins = Conflict::Twins {
        first: "read.file".into(),
        second: "read_file".into(),
        model_name: "docs_read_file".into(),
    };
    assert_eq!(refused, twins);
}

/// The scrubber for a local server given no variables, which has no secrets to blank.
fn no_secrets() -> Scrubber {
    let program = "/usr/local/bin/files-server".into();
    Scrubber::new(&McpServer::Local {
        program,
        args: Vec::new(),
        env: Vec::new(),
        working_dir: None,
    })
}

#[test]
fn outcome_of_text_content_is_each_piece_on_its_own_line() {
    let content = vec![Content::Text("one".into()), Content::Text("two".into())];
    let scrubber = no_secrets();
    assert_eq!(outcome(&scrubber, result(content, false, None)), Ok("one\ntwo".into()));
}

#[test]
fn outcome_without_content_is_the_structured_result() {
    let scrubber = no_secrets();
    let structured = Some(json!({ "count": 3 }));
    assert_eq!(
        outcome(&scrubber, result(Vec::new(), false, structured)),
        Ok(r#"{"count":3}"#.into())
    );
}

#[test]
fn outcome_of_a_tool_that_failed_is_an_error_with_its_words() {
    let scrubber = no_secrets();
    let content = vec![Content::Text("No such page.".into())];
    assert_eq!(outcome(&scrubber, result(content, true, None)), Err("No such page.".into()));
}

#[test]
fn outcome_longer_than_the_limit_is_cut_at_the_limit_and_says_so() {
    let scrubber = no_secrets();
    let content = vec![Content::Text("a".repeat(MAX_OUTPUT_CHARS + 5))];
    let text = outcome(&scrubber, result(content, false, None)).unwrap();
    let (kept, said) = text.split_once('\n').unwrap();
    assert_eq!(kept.len(), MAX_OUTPUT_CHARS);
    let cut =
        format!("[The tool returned more than {MAX_OUTPUT_CHARS} characters; the rest was cut.]");
    assert_eq!(said, cut);
}

#[test]
fn outcome_at_the_limit_is_whole_and_says_nothing_was_cut() {
    let scrubber = no_secrets();
    let whole = "a".repeat(MAX_OUTPUT_CHARS);
    let content = vec![Content::Text(whole.clone())];
    assert_eq!(outcome(&scrubber, result(content, false, None)), Ok(whole));
}

#[tokio::test]
async fn load_puts_stored_tools_in_place_without_starting_a_server() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let found = integrated.find("docs_echo").unwrap();
    assert_eq!((found.name.as_str(), found.remote.as_str()), ("docs.echo", "echo"));
    assert!(!held(&integrated).await, "loading started the server");
}

#[tokio::test]
async fn load_of_an_integration_whose_tool_takes_a_builtin_name_keeps_none_and_says_why() {
    let store = Store::in_memory().unwrap();
    let server = ServerRow::Http { host: "example.com".into() };
    let tools = vec![row("fetch")];
    let web = IntegrationRow { name: "web".into(), server, tools, last_error: None };
    store.insert_integration(web).await.unwrap();
    let integrated = Integrated::new(Arc::new(MemoryStore::default()));
    integrated.load(&store).await.unwrap();
    assert_eq!(integrated.tools(), Vec::<Arc<IntegratedTool>>::new());
    let why = store.integration("web").await.unwrap().unwrap().last_error.unwrap();
    assert!(why.contains("web.fetch"), "{why}");
}

/// A tool stored before Synevyr checked for a character is held to the check when the daemon
/// loads it, as a fresh tool list is, rather than kept until the next refresh.
#[tokio::test]
async fn load_leaves_out_a_stored_tool_a_tool_list_would_refuse_and_logs_why() {
    let log = Capture::start().unwrap();
    let store = Store::in_memory().unwrap();
    let mut tagged = row("summary");
    tagged.description = "Sums up a page.\u{e0049}\u{e0067}".into();
    let tools = vec![row("read\u{200b}_file"), tagged, row("search")];
    let server = ServerRow::Http { host: "example.com".into() };
    let notes = IntegrationRow { name: "notes".into(), server, tools, last_error: None };
    store.insert_integration(notes).await.unwrap();
    let integrated = Integrated::new(Arc::new(MemoryStore::default()));

    integrated.load(&store).await.unwrap();

    let names: Vec<String> = integrated.tools().iter().map(|tool| tool.name.clone()).collect();
    assert_eq!(names, ["notes.search"]);
    let text = log.text();
    assert!(text.contains("left out a tool: read\u{200b}_file's name holds U+200B"), "{text}");
    assert!(text.contains("left out a tool: summary's description holds U+E0049"), "{text}");
    assert_eq!(store.integration("notes").await.unwrap().unwrap().last_error, None);
}

#[tokio::test]
async fn run_connects_on_the_first_call_and_keeps_the_client_for_the_next() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let echo = integrated.find("docs.echo").unwrap();
    let said = integrated.run(&store, &echo, &json!({ "text": "Kyiv" })).await;
    assert_eq!(said, Ok("Kyiv".into()));
    let first = client(&integrated).await;
    let again = integrated.run(&store, &echo, &json!({ "text": "Lviv" })).await;
    assert_eq!(again, Ok("Lviv".into()));
    assert!(Arc::ptr_eq(&client(&integrated).await, &first), "the client was replaced");
    integrated.close_all().await;
}

#[tokio::test]
async fn run_after_the_server_crashed_fails_that_call_then_connects_again() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let crash = integrated.find("docs.crash").unwrap();
    let echo = integrated.find("docs.echo").unwrap();
    let why = integrated.run(&store, &crash, &json!({})).await.unwrap_err();
    assert!(why.contains("stopped"), "{why}");
    assert!(!held(&integrated).await, "the stopped client was kept");
    assert_eq!(last_error(&store).await, Some(why));
    let again = integrated.run(&store, &echo, &json!({ "text": "back" })).await;
    assert_eq!(again, Ok("back".into()));
    assert_eq!(last_error(&store).await, None);
    integrated.close_all().await;
}

#[tokio::test]
async fn run_blanks_an_env_value_out_of_a_result_and_a_crash_error() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let echo = integrated.find("docs.echo").unwrap();
    let said = integrated.run(&store, &echo, &json!({ "variable": "DISK_NOTE" })).await;
    assert_eq!(said, Ok("[DISK_NOTE]".into()));
    let crash = integrated.find("docs.crash").unwrap();
    let why = integrated.run(&store, &crash, &json!({})).await.unwrap_err();
    assert!(!why.contains(CRASH_SECRET), "{why}");
    assert!(why.contains(&CRASH_LINE.replace(CRASH_SECRET, "[DISK_NOTE]")), "{why}");
    integrated.close_all().await;
}

#[tokio::test]
async fn run_of_a_tool_that_failed_is_an_error_and_keeps_the_client() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let echo = integrated.find("docs.echo").unwrap();
    let arguments = json!({ "text": "No such page.", "fail": true });
    let failed = integrated.run(&store, &echo, &arguments).await;
    assert_eq!(failed, Err("No such page.".into()));
    assert!(held(&integrated).await, "a tool's own failure dropped the client");
    assert_eq!(last_error(&store).await, None);
    integrated.close_all().await;
}

#[tokio::test]
async fn run_of_a_tool_whose_integration_was_removed_says_so() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let echo = integrated.find("docs.echo").unwrap();
    let slot = integrated.uninstall("docs").unwrap();
    Integrated::close(slot).await;
    let refused = integrated.run(&store, &echo, &json!({ "text": "Kyiv" })).await;
    assert_eq!(refused, Err("The docs integration was removed.".into()));
    assert!(integrated.find("docs.echo").is_none());
}

#[tokio::test]
async fn close_all_takes_every_tool_away_and_stops_every_server() {
    let store = Store::in_memory().unwrap();
    let integrated = docs(&store).await;
    let echo = integrated.find("docs.echo").unwrap();
    integrated.run(&store, &echo, &json!({ "text": "Kyiv" })).await.unwrap();
    integrated.close_all().await;
    assert_eq!(integrated.tools(), Vec::<Arc<IntegratedTool>>::new());
    assert!(super::lock(&integrated.linked).is_empty());
}
