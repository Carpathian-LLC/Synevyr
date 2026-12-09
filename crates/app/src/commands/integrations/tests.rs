use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde_json::{Value, json};
use synevyr_daemon::{MemoryStore, SecretStore};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{IntegrationInfo, IntegrationStage, not_a_variable};
use synevyr_testkit::{
    FakeMcpHttp, HttpEra, TestDaemon, fake_server_command, fetched_python, not_unicode,
    serve_fake_mcp_if_asked,
};
use tauri::WebviewWindow;
use tauri::async_runtime::block_on;
use tauri::ipc::InvokeResponseBody;
use tauri::test::{MockRuntime, mock_builder};

use super::super::tests::{MESSAGE_LIMIT, failure, invoke, main_window};
use crate::backend::Backend;
use crate::error::NOT_FROM_THE_DAEMON;
use crate::shell::Shell;

/// The test a copy of this binary runs to become the fake MCP server.
const ENTRY: &str = "commands::integrations::tests::fake_server_entry_without_scenario_returns";

/// The window's channel id for an add's or a refresh's stages.
const ON_STAGE: u32 = 9;

/// A value distinctive enough that finding it anywhere it shouldn't be means it leaked.
const TOKEN: &str = "token-3f9e1b7c";

/// The entry point of the fake MCP server. In a normal run it returns at once and passes.
#[test]
fn fake_server_entry_without_scenario_returns() {
    serve_fake_mcp_if_asked();
}

/// A mock window with the app's own registration of every command. Its shell's `PATH` is the
/// folder of this test binary, which runs as the fake MCP server, its shell sets `TOKEN`, and
/// sets `NOT_TEXT` to a value that isn't valid Unicode. Each stage the window hears arrives on
/// the receiver.
fn console(daemon: &TestDaemon) -> (WebviewWindow<MockRuntime>, Receiver<IntegrationStage>) {
    let (sent, received) = mpsc::channel();
    let builder = mock_builder().channel_interceptor(move |_, channel, _, body| {
        if let (ON_STAGE, InvokeResponseBody::Json(stage)) = (channel.0, body) {
            // A stage after the test stopped listening has nobody to reach.
            let _ = sent.send(serde_json::from_str(stage).unwrap());
        }
        true
    });
    let program = fake_server_command(ENTRY).unwrap().program;
    let path = program.parent().unwrap().to_str().unwrap().to_owned();
    let shell = Shell::with(HashMap::from([
        ("PATH".to_owned(), path.into()),
        ("TOKEN".to_owned(), TOKEN.into()),
        ("NOT_TEXT".to_owned(), not_unicode()),
    ]));
    let secrets = Arc::new(MemoryStore::default());
    let backend = block_on(Backend::start(daemon.home().clone(), secrets, fetched_python()));
    let builder = builder.manage(backend.unwrap()).manage(shell);
    (main_window(builder.invoke_handler(crate::commands::handler())), received)
}

/// The fake MCP server as the add form sends it, started as `command`, with its scenario's
/// variable and each of `env` too, a name and a value, or `None` for the shell's.
fn local(name: &str, command: &str, env: &[(&str, Option<&str>)]) -> Value {
    let fake = fake_server_command(ENTRY).unwrap();
    let mut variables: Vec<Value> =
        fake.env.iter().map(|(name, value)| json!({ "name": name, "value": value })).collect();
    variables.extend(env.iter().map(|(name, value)| json!({ "name": name, "value": value })));
    let server =
        json!({ "kind": "stdio", "command": command, "args": fake.args, "env": variables });
    json!({ "name": name, "server": server })
}

/// A remote server at `url` as the add form sends it.
fn remote(name: &str, url: &str) -> Value {
    json!({ "name": name, "server": { "kind": "http", "url": url, "key": null } })
}

/// Adds `integration` from the window as request `request`, and waits for the answer.
fn add(
    window: &WebviewWindow<MockRuntime>,
    request: &str,
    integration: &Value,
) -> Result<Value, Value> {
    let args = json!({
        "request": request,
        "integration": integration,
        "onStage": format!("__CHANNEL__:{ON_STAGE}"),
    });
    invoke(window, "add_integration", args)
}

fn added(answer: Result<Value, Value>) -> IntegrationInfo {
    serde_json::from_value(answer.unwrap()).unwrap()
}

fn listed(window: &WebviewWindow<MockRuntime>) -> Vec<IntegrationInfo> {
    serde_json::from_value(invoke(window, "integrations", json!({})).unwrap()).unwrap()
}

fn tool_names(integration: &IntegrationInfo) -> Vec<&str> {
    integration.tools.iter().map(|tool| tool.name.as_str()).collect()
}

#[test]
fn new_integration_debug_of_a_local_server_shows_no_argument_or_value() {
    let server = json!({
        "kind": "stdio",
        "command": "server",
        "args": ["--key", TOKEN],
        "env": [{ "name": "KEY", "value": TOKEN }, { "name": "HOME", "value": null }],
    });
    let integration: super::NewIntegration =
        serde_json::from_value(json!({ "name": "docs", "server": server })).unwrap();
    let shown = format!("{integration:?}");
    assert!(!shown.contains(TOKEN), "{shown}");
    assert!(shown.contains("KEY") && shown.contains("HOME"), "{shown}");
}

#[test]
fn new_integration_debug_of_a_remote_server_shows_no_address_or_key() {
    let server =
        json!({ "kind": "http", "url": format!("https://{TOKEN}.example/mcp"), "key": TOKEN });
    let integration: super::NewIntegration =
        serde_json::from_value(json!({ "name": "web", "server": server })).unwrap();
    let shown = format!("{integration:?}");
    assert!(!shown.contains(TOKEN), "{shown}");
}

#[test]
fn add_integration_finds_a_bare_program_on_the_shells_path_and_a_bare_variable_in_the_shell() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, stages) = console(&daemon);
    let program = fake_server_command(ENTRY).unwrap().program;
    let file_name = program.file_name().unwrap().to_str().unwrap();
    let docs = added(add(&window, "a1", &local("docs", file_name, &[("TOKEN", None)])));
    assert!(tool_names(&docs).contains(&"docs.echo"), "{:?}", tool_names(&docs));
    assert_eq!(
        stages.try_iter().collect::<Vec<_>>(),
        [IntegrationStage::Connecting, IntegrationStage::Listing]
    );
    assert_eq!(listed(&window), [docs]);
    let kept = daemon.secrets().get("integration/docs/env/TOKEN").unwrap().unwrap();
    assert_eq!(kept.expose(), TOKEN);
}

#[test]
fn add_integration_of_a_remote_server_keeps_it_with_its_tools() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let fake = block_on(FakeMcpHttp::start(HttpEra::Modern)).unwrap();
    let web = added(add(&window, "a1", &remote("web", &fake.url())));
    assert!(tool_names(&web).contains(&"web.region"), "{:?}", tool_names(&web));
    assert_eq!(listed(&window), [web]);
}

#[test]
fn add_integration_of_a_program_the_shells_path_lacks_fails_on_the_command_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let error = add(&window, "a1", &local("docs", "files-server", &[]));
    assert_eq!(failure(error), (NOT_FROM_THE_DAEMON, Some("/server/command".to_owned())));
    assert_eq!(listed(&window), []);
}

/// The app's current folder is none the user chose, so `bin/files-server` could be anything.
#[test]
fn add_integration_of_a_relative_program_path_fails_on_the_command_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let relative = Path::new("bin").join("files-server");
    let error = add(&window, "a1", &local("docs", relative.to_str().unwrap(), &[]));
    assert_eq!(failure(error), (NOT_FROM_THE_DAEMON, Some("/server/command".to_owned())));
}

#[test]
fn add_integration_without_a_program_fails_on_the_command_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let error = add(&window, "a1", &local("docs", "", &[]));
    assert_eq!(failure(error), (NOT_FROM_THE_DAEMON, Some("/server/command".to_owned())));
}

#[test]
fn add_integration_with_a_bare_variable_the_shell_lacks_fails_on_that_variable() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let program = fake_server_command(ENTRY).unwrap().program;
    let integration = local("docs", program.to_str().unwrap(), &[("MISSING", None)]);
    let error = add(&window, "a1", &integration);
    assert_eq!(failure(error), (NOT_FROM_THE_DAEMON, Some("/server/env/MISSING".to_owned())));
}

#[test]
fn add_integration_with_a_bare_variable_the_shell_sets_to_invalid_text_fails_on_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let program = fake_server_command(ENTRY).unwrap().program;
    let integration = local("docs", program.to_str().unwrap(), &[("NOT_TEXT", None)]);
    let error = add(&window, "a1", &integration);
    assert_eq!(failure(error), (NOT_FROM_THE_DAEMON, Some("/server/env/NOT_TEXT".to_owned())));
}

#[test]
fn add_integration_with_a_variable_given_twice_fails_on_it_and_keeps_nothing() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let program = fake_server_command(ENTRY).unwrap().program;
    let twice = [("TOKEN", Some("typed")), ("TOKEN", None)];
    let error = add(&window, "a1", &local("docs", program.to_str().unwrap(), &twice));
    assert_eq!(failure(error), (NOT_FROM_THE_DAEMON, Some("/server/env/TOKEN".to_owned())));
    assert_eq!(listed(&window), []);
}

/// Refused before the shell is asked, with the daemon's own reason, so a bare `MY-TOKEN` isn't
/// called unset. A name holding `=` is checked whole, where joined into `A=B=c` and split
/// again it would have been kept as `A`.
#[test]
fn add_integration_with_a_variable_name_no_program_can_read_fails_on_it_with_the_daemons_reason() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let program = fake_server_command(ENTRY).unwrap().program;
    for (request, name, value) in [("a1", "MY-TOKEN", None), ("a2", "A=B", Some("c"))] {
        let integration = local("docs", program.to_str().unwrap(), &[(name, value)]);
        let error = add(&window, request, &integration).unwrap_err();
        assert_eq!(error["message"], json!(not_a_variable(name)));
        let refused_at = Some(format!("/server/env/{name}"));
        assert_eq!(failure(Err(error)), (NOT_FROM_THE_DAEMON, refused_at));
    }
    assert_eq!(listed(&window), []);
}

#[test]
fn add_integration_with_a_name_in_use_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let fake = block_on(FakeMcpHttp::start(HttpEra::Modern)).unwrap();
    added(add(&window, "a1", &remote("web", &fake.url())));
    let error = add(&window, "a2", &remote("web", &fake.url()));
    assert_eq!(failure(error), (ErrorCode::INTEGRATION_EXISTS.0, Some("/name".to_owned())));
}

/// Cancel on the add form stops the add while the server lists its tools, and nothing is kept.
#[test]
fn cancel_while_the_server_lists_its_tools_stops_the_add_and_keeps_nothing() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, stages) = console(&daemon);
    let fake = block_on(FakeMcpHttp::start(HttpEra::Modern)).unwrap();
    fake.hold_tool_listings();
    let adding = {
        let (window, integration) = (window.clone(), remote("web", &fake.url()));
        thread::spawn(move || add(&window, "a1", &integration))
    };
    block_on(fake.listing_held());
    assert_eq!(stages.recv_timeout(MESSAGE_LIMIT).unwrap(), IntegrationStage::Connecting);
    invoke(&window, "cancel", json!({ "request": "a1" })).unwrap();
    assert_eq!(failure(adding.join().unwrap()).0, ErrorCode::CANCELLED.0);
    assert_eq!(listed(&window), []);
}

#[test]
fn refresh_integration_sends_each_stage_and_returns_the_tools_offered_now() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, stages) = console(&daemon);
    let fake = block_on(FakeMcpHttp::start(HttpEra::Modern)).unwrap();
    let web = added(add(&window, "a1", &remote("web", &fake.url())));
    let _ = stages.try_iter().count();
    let args =
        json!({ "request": "r1", "name": "web", "onStage": format!("__CHANNEL__:{ON_STAGE}") });
    let refreshed = added(invoke(&window, "refresh_integration", args));
    assert_eq!(refreshed, web);
    assert_eq!(
        stages.try_iter().collect::<Vec<_>>(),
        [IntegrationStage::Connecting, IntegrationStage::Listing]
    );
}

#[test]
fn refresh_integration_no_one_added_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let args =
        json!({ "request": "r1", "name": "web", "onStage": format!("__CHANNEL__:{ON_STAGE}") });
    let error = invoke(&window, "refresh_integration", args);
    assert_eq!(failure(error), (ErrorCode::INTEGRATION_NOT_FOUND.0, Some("/name".to_owned())));
}

#[test]
fn remove_integration_takes_it_off_the_list() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let fake = block_on(FakeMcpHttp::start(HttpEra::Modern)).unwrap();
    added(add(&window, "a1", &remote("web", &fake.url())));
    invoke(&window, "remove_integration", json!({ "name": "web" })).unwrap();
    assert_eq!(listed(&window), []);
}

#[test]
fn remove_integration_no_one_added_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _) = console(&daemon);
    let error = invoke(&window, "remove_integration", json!({ "name": "web" }));
    assert_eq!(failure(error), (ErrorCode::INTEGRATION_NOT_FOUND.0, Some("/name".to_owned())));
}

#[cfg(unix)]
mod unix {
    use std::path::{Path, PathBuf};

    use serde_json::json;
    use synevyr_client::ClientError;
    use synevyr_protocol::methods::ServerSpec;
    use tauri::async_runtime::block_on;

    use super::super::{NewIntegration, prepared};
    use crate::shell::Shell;
    use crate::shell::tests::{NO_LIMIT, script};

    /// A local server started as `command`, taking each of `variables` from the user's shell.
    fn local_server(command: &str, variables: &[&str]) -> NewIntegration {
        let env: Vec<_> =
            variables.iter().map(|name| json!({ "name": name, "value": null })).collect();
        let server = json!({ "kind": "stdio", "command": command, "args": [], "env": env });
        serde_json::from_value(json!({ "name": "docs", "server": server })).unwrap()
    }

    /// A stand-in login shell kept in `folder`, which reads the file `rc` there each time it's
    /// started, as a shell reads its startup files, and that file's path.
    fn reading_rc(folder: &Path) -> (Shell, PathBuf) {
        let rc = folder.join("rc");
        let body = format!(". \"{}\"\nshift 3\nexec /bin/sh -c \"$1\"", rc.display());
        (Shell::login(script(folder, "sh", &body), NO_LIMIT), rc)
    }

    /// A person told a variable isn't set in their shell, or isn't valid text there, fixes it
    /// in their startup files and tries again without quitting the app.
    #[test]
    fn prepared_after_a_variable_the_shell_lacked_finds_it_once_the_shell_sets_it() {
        let variable = || "LATE_TOKEN".to_owned();
        let cases = [
            ("", ClientError::VariableNotSet { variable: variable() }),
            (
                "export LATE_TOKEN=\"$(printf '\\377')\"",
                ClientError::VariableNotText { variable: variable() },
            ),
        ];
        for (before, missed) in cases {
            let folder = tempfile::tempdir().unwrap();
            let (shell, rc) = reading_rc(folder.path());
            std::fs::write(&rc, before).unwrap();
            let server = || local_server("/opt/bin/server", &["LATE_TOKEN"]);
            let error = block_on(prepared(server(), &shell)).unwrap_err();
            assert_eq!(error.to_string(), missed.to_string());
            std::fs::write(&rc, "export LATE_TOKEN=set").unwrap();
            let params = block_on(prepared(server(), &shell)).unwrap();
            let ServerSpec::Stdio { env, .. } = params.server else { panic!("a local server") };
            assert_eq!(env.get("LATE_TOKEN").map(String::as_str), Some("set"), "{before}");
        }
    }

    /// A person told the app can't find a program adds its folder to `PATH` in their startup
    /// files and tries again without quitting the app.
    #[test]
    fn prepared_after_a_program_the_shells_path_lacked_finds_it_once_the_path_has_it() {
        let folder = tempfile::tempdir().unwrap();
        let tools = folder.path().join("tools");
        std::fs::create_dir(&tools).unwrap();
        let program = script(&tools, "late-server", "exit 0");
        let (shell, rc) = reading_rc(folder.path());
        std::fs::write(&rc, "export PATH=/usr/bin:/bin").unwrap();
        let error = block_on(prepared(local_server("late-server", &[]), &shell)).unwrap_err();
        let missed = ClientError::ProgramNotFound { program: "late-server".to_owned() };
        assert_eq!(error.to_string(), missed.to_string());
        let path = format!("export PATH=\"{}:/usr/bin:/bin\"", tools.display());
        std::fs::write(&rc, path).unwrap();
        let params = block_on(prepared(local_server("late-server", &[]), &shell)).unwrap();
        let ServerSpec::Stdio { command, .. } = params.server else { panic!("a local server") };
        assert_eq!(Path::new(&command), program);
    }
}
