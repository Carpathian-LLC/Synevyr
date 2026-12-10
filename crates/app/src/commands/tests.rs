use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::Duration;

use serde_json::{Value, json};
use synevyr_daemon::MemoryStore;
use synevyr_daemon::tools::MAX_PREAUTHORIZED_CALLS;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CallGrant, CallStatus, CompleteResult, Grade, MAX_MEMORY_CHARS, MemoryInfo, MemoryState,
    PlaybookInfo, SkillInfo, StepSpec, ToolCallInfo, ToolInfo, Wire, WorkflowInfo,
};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, call, fetched_python};
use tauri::async_runtime::block_on;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{
    AppHandle, Builder, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, generate_handler,
};

use super::SYNEVYR_PAGE;
use crate::backend::Backend;
use crate::login::Launcher;
use crate::navigation::Browser;
use crate::window::MAIN;

/// The console's calls into the app, which hold the address its footer link shows, the memory
/// length its count checks against and the pre-authorized calls a playbook's hint promises.
pub(super) const CONSOLE_API: &str = include_str!("../../../../console/src/api.ts");

#[test]
fn synevyr_page_is_the_address_the_console_link_shows() {
    assert!(CONSOLE_API.contains(&format!("\"{SYNEVYR_PAGE}\"")));
}

#[test]
fn memory_length_the_console_counts_against_is_the_one_the_daemon_keeps() {
    assert!(CONSOLE_API.contains(&format!("export const MAX_MEMORY_CHARS = {MAX_MEMORY_CHARS};")));
}

#[test]
fn preauthorized_calls_the_console_promises_are_the_ones_the_daemon_runs_unasked() {
    let limit = format!("export const MAX_PREAUTHORIZED_CALLS = {MAX_PREAUTHORIZED_CALLS};");
    assert!(CONSOLE_API.contains(&limit));
}

/// The name of every command the console calls, which `console/src/commands.test.ts` holds
/// equal to the names `api.ts` invokes.
const CONSOLE_COMMANDS: &str = include_str!("../../../../console/src/commands.json");

#[test]
fn handler_registers_each_command_the_console_calls_and_no_other() {
    let mut called: Vec<String> = serde_json::from_str(CONSOLE_COMMANDS).unwrap();
    called.sort();
    let mut registered = super::COMMANDS.to_vec();
    registered.sort_unstable();
    assert_eq!(registered, called);
}

/// A browser that opens nothing and sends the test the thread it was called on.
#[expect(clippy::unnecessary_wraps, reason = "a `Browser` is a function that returns a Result")]
fn record_thread(app: &AppHandle<MockRuntime>, _: &str) -> Result<(), tauri_plugin_opener::Error> {
    app.state::<Sender<ThreadId>>().send(thread::current().id()).unwrap();
    Ok(())
}

/// A synchronous command runs on the thread that hands it the window's call, which in the app
/// is the main thread, so a browser call there freezes the window until the system returns.
#[test]
fn open_synevyr_page_calls_the_browser_off_the_thread_the_window_calls_on() {
    let (sent, called_on) = mpsc::channel::<ThreadId>();
    let builder = mock_builder().manage(Browser(record_thread)).manage(sent);
    let window = main_window(builder.invoke_handler(generate_handler![super::open_synevyr_page]));
    invoke(&window, "open_synevyr_page", json!({})).unwrap();
    assert_ne!(called_on.recv().unwrap(), thread::current().id());
}

/// A launcher the system couldn't build, as when it can't say where the running app is. The
/// app opens all the same, and neither command reaches the system's login items.
#[test]
fn login_commands_without_a_launcher_say_why_and_where_to_add_synevyr_instead() {
    let unavailable = std::io::Error::other("no path for the running app");
    let builder = mock_builder().manage(Launcher::from(Err(auto_launch::Error::Io(unavailable))));
    let window = main_window(
        builder.invoke_handler(generate_handler![super::opens_at_login, super::set_opens_at_login]),
    );
    for (command, args) in
        [("opens_at_login", json!({})), ("set_opens_at_login", json!({ "open": true }))]
    {
        let error = invoke(&window, command, args).unwrap_err();
        let message = error["message"].as_str().unwrap();
        let reason = "Synevyr couldn't check or change Open at login (no path for the running \
                      app). You can add Synevyr to the login items in your system settings \
                      instead.";
        assert_eq!(message, reason, "{command}");
    }
}

/// The main window of the mock app `builder` makes.
pub(super) fn main_window(builder: Builder<MockRuntime>) -> WebviewWindow<MockRuntime> {
    let app = builder.build(mock_context(noop_assets())).unwrap();
    WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build().unwrap()
}

/// A mock main window whose commands reach `daemon`. Everything async runs on Tauri's
/// runtime, which keeps going while [`invoke`] blocks the test's thread on the answer.
pub(super) fn console(daemon: &TestDaemon) -> WebviewWindow<MockRuntime> {
    console_on(daemon, mock_builder())
}

/// [`console`], built from `builder`, with the app's own registration of every command.
pub(super) fn console_on(
    daemon: &TestDaemon,
    builder: Builder<MockRuntime>,
) -> WebviewWindow<MockRuntime> {
    let secrets = Arc::new(MemoryStore::default());
    let backend = block_on(Backend::start(daemon.home().clone(), secrets, fetched_python()));
    main_window(builder.manage(backend.unwrap()).invoke_handler(super::handler()))
}

/// Calls `command` with `args` the way the console's `invoke` does, from the page `window`
/// shows, and returns the answer or the error the console would get.
pub(super) fn invoke(
    window: &WebviewWindow<MockRuntime>,
    command: &str,
    args: Value,
) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: command.to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: window.url().unwrap(),
        body: InvokeBody::Json(args),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: INVOKE_KEY.to_owned(),
    };
    get_ipc_response(window, request).map(|answer| answer.deserialize().unwrap())
}

/// The workflow the console's editor sends, with one model step named `step`.
pub(super) fn workflow(name: &str, step: &str) -> Value {
    json!({
        "name": name,
        "description": "",
        "steps": [{ "name": step, "kind": "model", "model": null, "instruction": "" }],
    })
}

/// `spec` as the console's editor sends it: `replaces` names the saved one it edits, if any.
fn replacing(mut spec: Value, replaces: Option<&str>) -> Value {
    if let (Some(fields), Some(old)) = (spec.as_object_mut(), replaces) {
        fields.insert("replaces".to_owned(), json!(old));
    }
    spec
}

/// The console's save of `spec`: `replaces` names the saved workflow it edits, if any.
pub(super) fn save(window: &WebviewWindow<MockRuntime>, spec: Value, replaces: Option<&str>) {
    invoke(window, "save_workflow", json!({ "spec": replacing(spec, replaces) })).unwrap();
}

/// Each saved workflow's name and the names of its steps.
fn saved(window: &WebviewWindow<MockRuntime>) -> Vec<(String, Vec<String>)> {
    let answer = invoke(window, "workflows", json!({})).unwrap();
    let workflows: Vec<WorkflowInfo> = serde_json::from_value(answer).unwrap();
    let steps = |steps: Vec<StepSpec>| steps.into_iter().map(|step| step.name).collect();
    workflows.into_iter().map(|info| (info.name, steps(info.steps))).collect()
}

#[test]
fn save_workflow_with_replaces_its_own_name_edits_the_saved_workflow() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save(&window, workflow("draft", "Draft"), None);
    save(&window, workflow("draft", "Review"), Some("draft"));
    assert_eq!(saved(&window), [("draft".to_owned(), vec!["Review".to_owned()])]);
}

#[test]
fn save_workflow_with_replaces_another_name_renames_the_saved_workflow() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save(&window, workflow("draft", "Draft"), None);
    save(&window, workflow("review", "Draft"), Some("draft"));
    assert_eq!(saved(&window), [("review".to_owned(), vec!["Draft".to_owned()])]);
}

#[test]
fn tools_lists_each_tool_with_its_grade_and_floor() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let tools: Vec<ToolInfo> =
        serde_json::from_value(invoke(&window, "tools", json!({})).unwrap()).unwrap();
    let fetch = tools.iter().find(|tool| tool.name == "web.fetch").unwrap();
    assert_eq!((fetch.grade, fetch.floor), (Grade::G2, Grade::G2));
    assert!(tools.iter().any(|tool| tool.name == "time.now"));
}

#[test]
fn grade_tool_raises_a_tool_and_returns_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let raised = invoke(&window, "grade_tool", json!({ "tool": "time.now", "grade": "G2" }));
    let raised: ToolInfo = serde_json::from_value(raised.unwrap()).unwrap();
    assert_eq!((raised.grade, raised.floor), (Grade::G2, Grade::G0));
}

#[test]
fn grade_tool_below_the_floor_fails_on_the_grade_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "grade_tool", json!({ "tool": "web.fetch", "grade": "G1" }));
    assert_eq!(failure(error), (ErrorCode::GRADE_BELOW_FLOOR.0, Some("/grade".to_owned())));
}

#[test]
fn grade_tool_for_an_unknown_tool_fails_on_the_tool_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "grade_tool", json!({ "tool": "nothing.here", "grade": "G2" }));
    assert_eq!(failure(error), (ErrorCode::TOOL_NOT_FOUND.0, Some("/tool".to_owned())));
}

#[test]
fn auto_tool_puts_a_tool_on_auto_at_its_grade_and_returns_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let on = invoke(&window, "auto_tool", json!({ "tool": "web.fetch", "auto": true }));
    let on: ToolInfo = serde_json::from_value(on.unwrap()).unwrap();
    assert_eq!((on.auto, on.grade), (true, Grade::G2));
}

#[test]
fn auto_tool_for_an_unknown_tool_fails_on_the_tool_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "auto_tool", json!({ "tool": "nothing.here", "auto": true }));
    assert_eq!(failure(error), (ErrorCode::TOOL_NOT_FOUND.0, Some("/tool".to_owned())));
}

#[test]
fn decide_call_with_nothing_waiting_fails_on_the_call_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "decide_call", json!({ "call": "c-none-0-0", "approve": true }));
    assert_eq!(failure(error), (ErrorCode::CALL_NOT_WAITING.0, Some("/call".to_owned())));
}

/// The code and field of a failed command, as the window reads them.
pub(super) fn failure(answer: Result<Value, Value>) -> (i32, Option<String>) {
    let error = answer.unwrap_err();
    let code = error["code"].as_i64().and_then(|code| i32::try_from(code).ok()).unwrap();
    (code, error["field"].as_str().map(str::to_owned))
}

/// The window's channel ids for an answer's text and its tool calls.
const ON_DELTA: u32 = 7;
const ON_CALL: u32 = 8;

/// Longer than any answer here takes; reached only when a message the test waits for is lost.
pub(super) const MESSAGE_LIMIT: Duration = Duration::from_secs(10);

/// A console connected to `fake` with `time.now` raised to G2, so each call of it waits for a
/// person. Each channel message arrives on the receiver with its channel's id.
pub(super) fn console_with_a_waiting_call(
    daemon: &TestDaemon,
    fake: &FakeProvider,
) -> (WebviewWindow<MockRuntime>, Receiver<(u32, Value)>) {
    let (sent, received) = mpsc::channel();
    let builder = mock_builder().channel_interceptor(move |_, channel, _, body| {
        if let InvokeResponseBody::Json(message) = body {
            // A message after the test stopped listening has nobody to reach.
            let _ = sent.send((channel.0, serde_json::from_str(message).unwrap()));
        }
        true
    });
    let window = console_on(daemon, builder);
    connect(&window, fake);
    invoke(&window, "grade_tool", json!({ "tool": "time.now", "grade": "G2" })).unwrap();
    (window, received)
}

/// Connects `fake` from the window, as Ollama.
fn connect(window: &WebviewWindow<MockRuntime>, fake: &FakeProvider) {
    let provider = json!({ "catalog": "ollama", "baseUrl": fake.base_url() });
    invoke(window, "add_provider", provider).unwrap();
}

/// A provider whose model reads the clock `times` times in one reply, then answers.
pub(super) fn clock_reader_of(times: usize) -> FakeProvider {
    let calls = vec![call("time_now", json!({})); times];
    let reply = Reply::calls_then_answers(calls, "It's noon.");
    block_on(FakeProvider::start(Wire::OpenAi, &["m"], reply)).unwrap()
}

/// A provider whose model reads the clock once, then answers.
fn clock_reader() -> FakeProvider {
    clock_reader_of(1)
}

/// Asks from another thread, as the window does while it goes on taking clicks.
fn ask_in_background(window: &WebviewWindow<MockRuntime>) -> JoinHandle<Result<Value, Value>> {
    let window = window.clone();
    thread::spawn(move || {
        let messages = json!([{ "role": "user", "content": "What time is it?" }]);
        asked(&window, &json!({ "model": null, "messages": messages }))
    })
}

/// Asks `question` the way Chat does, and waits for the answer.
fn asked(window: &WebviewWindow<MockRuntime>, question: &Value) -> Result<Value, Value> {
    let args = json!({
        "request": "r1",
        "question": question,
        "onDelta": format!("__CHANNEL__:{ON_DELTA}"),
        "onCall": format!("__CHANNEL__:{ON_CALL}"),
    });
    invoke(window, "ask", args)
}

/// The first call the window hears is waiting, after every call change before it.
fn first_waiting(received: &Receiver<(u32, Value)>) -> (ToolCallInfo, Vec<CallStatus>) {
    let mut seen = Vec::new();
    loop {
        let (channel, message) = received.recv_timeout(MESSAGE_LIMIT).unwrap();
        if channel != ON_CALL {
            continue;
        }
        let call: ToolCallInfo = serde_json::from_value(message).unwrap();
        seen.push(call.status);
        if call.status == CallStatus::Waiting {
            return (call, seen);
        }
    }
}

#[test]
fn ask_sends_the_window_each_call_change_and_runs_a_call_decide_call_approves() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let fake = clock_reader();
    let (window, received) = console_with_a_waiting_call(&daemon, &fake);
    let asking = ask_in_background(&window);
    let (call, _) = first_waiting(&received);
    assert_eq!((call.tool.as_str(), call.grade), ("time.now", Grade::G2));
    let decided = invoke(&window, "decide_call", json!({ "call": call.id, "approve": true }));
    let decided: ToolCallInfo = serde_json::from_value(decided.unwrap()).unwrap();
    assert_ne!(decided.status, CallStatus::Waiting);
    let answer: CompleteResult = serde_json::from_value(asking.join().unwrap().unwrap()).unwrap();
    assert!(answer.text.contains("It's noon."), "{}", answer.text);
    let later: Vec<CallStatus> = received
        .try_iter()
        .filter(|(channel, _)| *channel == ON_CALL)
        .map(|(_, message)| serde_json::from_value::<ToolCallInfo>(message).unwrap().status)
        .collect();
    assert_eq!(later.last(), Some(&CallStatus::Done), "{later:?}");
}

#[test]
fn ask_with_a_call_decide_call_declines_answers_without_running_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let fake = clock_reader();
    let (window, received) = console_with_a_waiting_call(&daemon, &fake);
    let asking = ask_in_background(&window);
    let (call, _) = first_waiting(&received);
    let decided = invoke(&window, "decide_call", json!({ "call": call.id, "approve": false }));
    let decided: ToolCallInfo = serde_json::from_value(decided.unwrap()).unwrap();
    assert_eq!(decided.status, CallStatus::Declined);
    asking.join().unwrap().unwrap();
}

#[test]
fn decide_call_standing_lets_the_chats_later_calls_of_the_tool_run_without_asking() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let fake = clock_reader_of(2);
    let (window, received) = console_with_a_waiting_call(&daemon, &fake);
    let asking = ask_in_background(&window);
    let (call, _) = first_waiting(&received);
    let standing = json!({ "call": call.id, "approve": true, "standing": true });
    invoke(&window, "decide_call", standing).unwrap();
    let later = loop {
        let (channel, message) = received.recv_timeout(MESSAGE_LIMIT).unwrap();
        if channel != ON_CALL {
            continue;
        }
        let seen: ToolCallInfo = serde_json::from_value(message).unwrap();
        let moving = matches!(seen.status, CallStatus::Pending | CallStatus::Running);
        if seen.id != call.id && !moving {
            break seen;
        }
    };
    let grant = Some(CallGrant::Standing { call: call.id });
    assert_eq!((later.status, later.grant), (CallStatus::Done, grant));
    asking.join().unwrap().unwrap();
}

/// Leaving Chat or pressing Stop cancels the answer, and a call still waiting goes with it.
#[test]
fn cancel_while_a_call_waits_stops_the_answer_and_the_call_never_runs() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let fake = clock_reader();
    let (window, received) = console_with_a_waiting_call(&daemon, &fake);
    let asking = ask_in_background(&window);
    let (call, _) = first_waiting(&received);
    invoke(&window, "cancel", json!({ "request": "r1" })).unwrap();
    assert_eq!(failure(asking.join().unwrap()).0, ErrorCode::CANCELLED.0);
    let late = invoke(&window, "decide_call", json!({ "call": call.id, "approve": true }));
    assert_eq!(failure(late), (ErrorCode::CALL_NOT_WAITING.0, Some("/call".to_owned())));
}

/// A playbook as the console's editor sends it, offering `tools` and pre-authorizing
/// `preauthorized`.
fn analyst(name: &str, tools: &[&str], preauthorized: &[&str]) -> Value {
    json!({
        "name": name,
        "description": "Works through numbers step by step.",
        "instructions": "Show your working.",
        "tools": tools,
        "preauthorized": preauthorized,
        "model": null,
    })
}

/// The console's save of the playbook `spec`, which edits the saved one `replaces` names.
fn save_playbook(
    window: &WebviewWindow<MockRuntime>,
    spec: Value,
    replaces: Option<&str>,
) -> Result<Value, Value> {
    invoke(window, "save_playbook", json!({ "spec": replacing(spec, replaces) }))
}

/// Every saved playbook, as the Playbooks screen lists them.
fn playbooks(window: &WebviewWindow<MockRuntime>) -> Vec<PlaybookInfo> {
    serde_json::from_value(invoke(window, "playbooks", json!({})).unwrap()).unwrap()
}

/// The name of every saved playbook.
fn playbook_names(window: &WebviewWindow<MockRuntime>) -> Vec<String> {
    playbooks(window).into_iter().map(|info| info.playbook.name).collect()
}

/// The code and field of a refused save of the playbook `spec`.
fn refused(window: &WebviewWindow<MockRuntime>, spec: Value) -> (i32, Option<String>) {
    failure(save_playbook(window, spec, None))
}

#[test]
fn playbooks_lists_the_starters_with_their_tools() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let listed = playbooks(&window);
    let names: Vec<&str> = listed.iter().map(|info| info.playbook.name.as_str()).collect();
    assert!(names.is_sorted(), "{names:?}");
    assert!(["Blue team", "Researcher", "Writer"].iter().all(|name| names.contains(name)));
    let researcher = listed.iter().find(|info| info.playbook.name == "Researcher").unwrap();
    assert_eq!(researcher.playbook.preauthorized, ["web.fetch"]);
}

#[test]
fn save_playbook_without_replaces_adds_the_playbook_as_saved() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let spec = analyst("Analyst", &["math.calculate", "time.now"], &["math.calculate"]);
    let saved = save_playbook(&window, spec, None).unwrap();
    let saved: PlaybookInfo = serde_json::from_value(saved).unwrap();
    assert_eq!(saved.playbook.tools, ["math.calculate", "time.now"]);
    assert_eq!(saved.playbook.preauthorized, ["math.calculate"]);
    assert!(playbook_names(&window).contains(&"Analyst".to_owned()));
}

#[test]
fn save_playbook_with_replaces_another_name_renames_the_saved_playbook() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save_playbook(&window, analyst("Analyst", &[], &[]), None).unwrap();
    save_playbook(&window, analyst("Numbers analyst", &[], &[]), Some("Analyst")).unwrap();
    let names = playbook_names(&window);
    assert!(names.contains(&"Numbers analyst".to_owned()), "{names:?}");
    assert!(!names.contains(&"Analyst".to_owned()), "{names:?}");
}

#[test]
fn save_playbook_with_a_saved_name_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let refusal = refused(&window, analyst("Writer", &[], &[]));
    assert_eq!(refusal, (ErrorCode::PLAYBOOK_EXISTS.0, Some("/name".to_owned())));
}

#[test]
fn save_playbook_with_a_blank_name_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let refusal = refused(&window, analyst("  ", &[], &[]));
    assert_eq!(refusal, (ErrorCode::INVALID_PARAMS.0, Some("/name".to_owned())));
}

#[test]
fn save_playbook_with_a_line_break_in_the_description_fails_on_the_description_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let mut spec = analyst("Analyst", &[], &[]);
    spec["description"] = json!("Works through numbers.\nStep by step.");
    assert_eq!(
        refused(&window, spec),
        (ErrorCode::INVALID_PARAMS.0, Some("/description".to_owned()))
    );
}

#[test]
fn save_playbook_with_blank_instructions_fails_on_the_instructions_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let mut spec = analyst("Analyst", &[], &[]);
    spec["instructions"] = json!(" ");
    assert_eq!(
        refused(&window, spec),
        (ErrorCode::INVALID_PARAMS.0, Some("/instructions".to_owned()))
    );
}

#[test]
fn save_playbook_with_an_unknown_tool_fails_on_that_tools_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let refusal = refused(&window, analyst("Analyst", &["time.now", "nothing.here"], &[]));
    assert_eq!(refusal, (ErrorCode::TOOL_NOT_FOUND.0, Some("/tools/1".to_owned())));
}

#[test]
fn save_playbook_preauthorizing_an_unknown_tool_fails_on_that_preauthorized_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let refusal = refused(&window, analyst("Analyst", &[], &["nothing.here"]));
    assert_eq!(refusal, (ErrorCode::TOOL_NOT_FOUND.0, Some("/preauthorized/0".to_owned())));
}

#[test]
fn save_playbook_preauthorizing_a_tool_it_doesnt_offer_fails_on_that_preauthorized_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let refusal = refused(&window, analyst("Analyst", &["time.now"], &["time.now", "web.fetch"]));
    assert_eq!(refusal, (ErrorCode::INVALID_PARAMS.0, Some("/preauthorized/1".to_owned())));
}

#[test]
fn save_playbook_preauthorizing_a_tool_at_g3_fails_on_that_preauthorized_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    invoke(&window, "grade_tool", json!({ "tool": "web.fetch", "grade": "G3" })).unwrap();
    let refusal = refused(&window, analyst("Analyst", &["web.fetch"], &["web.fetch"]));
    assert_eq!(refusal, (ErrorCode::INVALID_PARAMS.0, Some("/preauthorized/0".to_owned())));
}

#[test]
fn remove_playbook_takes_it_off_the_list() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let before = playbook_names(&window);
    invoke(&window, "remove_playbook", json!({ "name": "Writer" })).unwrap();
    let kept: Vec<String> = before.into_iter().filter(|name| name != "Writer").collect();
    assert_eq!(playbook_names(&window), kept);
}

#[test]
fn remove_playbook_no_one_saved_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "remove_playbook", json!({ "name": "Poet" }));
    assert_eq!(failure(error), (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/name".to_owned())));
}

/// A workflow called `name` whose one model step takes on the playbook `playbook`.
fn briefed(name: &str, playbook: &str) -> Value {
    let step = json!({
        "name": "Draft",
        "kind": "model",
        "model": null,
        "instruction": "",
        "playbook": playbook,
    });
    json!({ "name": name, "description": "", "steps": [step] })
}

#[test]
fn remove_playbook_a_workflow_uses_fails_on_the_name_field_naming_the_workflow() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save(&window, briefed("Weekly brief", "Writer"), None);
    let error = invoke(&window, "remove_playbook", json!({ "name": "Writer" })).unwrap_err();
    assert!(error["message"].as_str().unwrap().contains("Weekly brief"), "{error}");
    assert_eq!(failure(Err(error)), (ErrorCode::PLAYBOOK_IN_USE.0, Some("/name".to_owned())));
}

#[test]
fn save_workflow_keeps_the_playbook_a_step_names() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save(&window, briefed("Weekly brief", "Writer"), None);
    let answer = invoke(&window, "workflows", json!({})).unwrap();
    let workflows: Vec<WorkflowInfo> = serde_json::from_value(answer).unwrap();
    let step = workflows.into_iter().flat_map(|info| info.steps).next().unwrap();
    assert_eq!(step.playbook.as_deref(), Some("Writer"));
}

#[test]
fn save_workflow_with_a_step_playbook_no_one_saved_fails_on_that_steps_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let spec = briefed("Weekly brief", "Poet");
    let error = invoke(&window, "save_workflow", json!({ "spec": spec }));
    assert_eq!(
        failure(error),
        (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/steps/0/playbook".to_owned()))
    );
}

#[test]
fn save_workflow_with_a_playbook_on_an_approval_step_fails_on_that_steps_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let mut spec = briefed("Weekly brief", "Writer");
    spec["steps"][0]["kind"] = json!("approval");
    let error = invoke(&window, "save_workflow", json!({ "spec": spec }));
    assert_eq!(failure(error), (ErrorCode::INVALID_PARAMS.0, Some("/steps/0/playbook".to_owned())));
}

/// A console connected to a model that streams `reply`.
fn console_asking(daemon: &TestDaemon, reply: Reply) -> (WebviewWindow<MockRuntime>, FakeProvider) {
    let fake = block_on(FakeProvider::start(Wire::OpenAi, &["m"], reply)).unwrap();
    let window = console(daemon);
    connect(&window, &fake);
    (window, fake)
}

/// The chat Chat sends with one question, taking on `playbook`.
fn question_for(playbook: &str) -> Value {
    let messages = json!([{ "role": "user", "content": "Tighten this: the meeting moved." }]);
    json!({ "model": null, "messages": messages, "playbook": playbook })
}

#[test]
fn ask_with_a_playbook_tells_the_model_its_instructions_first() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, fake) = console_asking(&daemon, Reply::Text(vec!["Done.".into()]));
    asked(&window, &question_for("Writer")).unwrap();
    let body = fake.completions().into_iter().next().unwrap();
    assert_eq!(body["messages"][0]["role"], "system", "{body}");
}

#[test]
fn ask_with_a_playbook_no_one_saved_fails_on_the_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _fake) = console_asking(&daemon, Reply::Text(vec!["Done.".into()]));
    let error = asked(&window, &question_for("Poet"));
    assert_eq!(failure(error), (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/playbook".to_owned())));
}

#[test]
fn ask_with_a_tool_playbook_and_a_model_without_tools_fails_on_the_model_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _fake) = console_asking(&daemon, Reply::RefusesTools(vec!["Hi.".into()]));
    let error = asked(&window, &question_for("Researcher"));
    assert_eq!(failure(error), (ErrorCode::PLAYBOOK_NEEDS_TOOLS.0, Some("/model".to_owned())));
}

/// A skill as the console's editor sends it, teaching `text`.
fn skill(name: &str, text: &str) -> Value {
    json!({ "name": name, "description": "Lays figures out so they compare.", "text": text })
}

/// The console's save of the skill `spec`, which edits the saved one `replaces` names.
fn save_skill(
    window: &WebviewWindow<MockRuntime>,
    spec: Value,
    replaces: Option<&str>,
) -> Result<Value, Value> {
    invoke(window, "save_skill", json!({ "spec": replacing(spec, replaces) }))
}

/// The name of every saved skill, as the Skills screen lists them.
fn skill_names(window: &WebviewWindow<MockRuntime>) -> Vec<String> {
    let listed: Vec<SkillInfo> =
        serde_json::from_value(invoke(window, "skills", json!({})).unwrap()).unwrap();
    listed.into_iter().map(|info| info.skill.name).collect()
}

/// The skills the saved playbook `name` includes, in order.
fn skills_of(window: &WebviewWindow<MockRuntime>, name: &str) -> Vec<String> {
    let found = playbooks(window).into_iter().find(|info| info.playbook.name == name);
    found.unwrap().playbook.skills
}

#[test]
fn skills_lists_the_starters_by_name() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let names = skill_names(&window);
    assert!(names.is_sorted(), "{names:?}");
    let first = ["Phishing triage", "Plain language", "Source checking"];
    assert!(first.iter().all(|name| names.contains(&(*name).to_owned())), "{names:?}");
}

#[test]
fn save_skill_without_replaces_adds_the_skill_as_saved() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let saved = save_skill(&window, skill("Tables", "Put figures in a table."), None).unwrap();
    let saved: SkillInfo = serde_json::from_value(saved).unwrap();
    assert_eq!(saved.skill.text, "Put figures in a table.");
    assert!(skill_names(&window).contains(&"Tables".to_owned()));
}

#[test]
fn save_skill_with_replaces_another_name_renames_it_in_the_playbooks_that_include_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let spec = skill("Plain words", "Short sentences and common words.");
    save_skill(&window, spec, Some("Plain language")).unwrap();
    assert!(!skill_names(&window).contains(&"Plain language".to_owned()));
    assert_eq!(skills_of(&window, "Writer"), ["Plain words"]);
}

#[test]
fn save_skill_with_a_saved_name_fails_on_the_name_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = save_skill(&window, skill("Plain language", "Short sentences."), None);
    assert_eq!(failure(error), (ErrorCode::SKILL_EXISTS.0, Some("/name".to_owned())));
}

#[test]
fn save_skill_with_blank_text_fails_on_the_text_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = save_skill(&window, skill("Tables", " "), None);
    assert_eq!(failure(error), (ErrorCode::INVALID_PARAMS.0, Some("/text".to_owned())));
}

#[test]
fn remove_skill_takes_it_off_the_list() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    save_skill(&window, skill("Tables", "Put figures in a table."), None).unwrap();
    invoke(&window, "remove_skill", json!({ "name": "Tables" })).unwrap();
    assert!(!skill_names(&window).contains(&"Tables".to_owned()));
}

#[test]
fn remove_skill_a_playbook_includes_fails_on_the_name_field_naming_the_playbook() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "remove_skill", json!({ "name": "Plain language" })).unwrap_err();
    assert!(error["message"].as_str().unwrap().contains("Writer"), "{error}");
    assert_eq!(failure(Err(error)), (ErrorCode::SKILL_IN_USE.0, Some("/name".to_owned())));
}

#[test]
fn save_playbook_keeps_its_skills_in_the_order_given() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let mut spec = analyst("Analyst", &[], &[]);
    spec["skills"] = json!(["Source checking", "Plain language"]);
    save_playbook(&window, spec, None).unwrap();
    assert_eq!(skills_of(&window, "Analyst"), ["Source checking", "Plain language"]);
}

#[test]
fn save_playbook_with_an_unknown_skill_fails_on_that_skills_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let mut spec = analyst("Analyst", &[], &[]);
    spec["skills"] = json!(["Plain language", "Poetry"]);
    assert_eq!(
        refused(&window, spec),
        (ErrorCode::SKILL_NOT_FOUND.0, Some("/skills/1".to_owned()))
    );
}

/// The memories the Memories screen lists for `filter`, newest first.
fn memories(window: &WebviewWindow<MockRuntime>, filter: Value) -> Vec<MemoryInfo> {
    serde_json::from_value(invoke(window, "memories", filter).unwrap()).unwrap()
}

/// The console's write of `text` as a memory of `playbook`.
fn write_memory(
    window: &WebviewWindow<MockRuntime>,
    playbook: &str,
    text: &str,
) -> Result<Value, Value> {
    invoke(window, "write_memory", json!({ "playbook": playbook, "text": text }))
}

/// The memory a [`write_memory`] that succeeds saves.
fn written(window: &WebviewWindow<MockRuntime>, playbook: &str, text: &str) -> MemoryInfo {
    serde_json::from_value(write_memory(window, playbook, text).unwrap()).unwrap()
}

/// The text of each memory listed for `filter`, newest first.
fn texts(window: &WebviewWindow<MockRuntime>, filter: Value) -> Vec<String> {
    memories(window, filter).into_iter().map(|memory| memory.text).collect()
}

#[test]
fn write_memory_keeps_it_for_that_playbook_alone() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let memory = written(&window, "Writer", "The reader is the finance team.");
    assert_eq!(memory.state, MemoryState::Kept);
    assert_eq!(memories(&window, json!({ "playbook": "Writer" })), [memory]);
    assert_eq!(memories(&window, json!({ "playbook": "Researcher" })), Vec::<MemoryInfo>::new());
}

#[test]
fn write_memory_for_a_playbook_no_one_saved_fails_on_the_playbook_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = write_memory(&window, "Poet", "Rhymes in couplets.");
    assert_eq!(failure(error), (ErrorCode::PLAYBOOK_NOT_FOUND.0, Some("/playbook".to_owned())));
}

#[test]
fn write_memory_longer_than_the_limit_fails_on_the_text_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = write_memory(&window, "Writer", &"a".repeat(MAX_MEMORY_CHARS + 1));
    assert_eq!(failure(error), (ErrorCode::INVALID_PARAMS.0, Some("/text".to_owned())));
}

#[test]
fn keep_memory_with_text_edits_the_kept_memory() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let memory = written(&window, "Writer", "The reader is the finance team.");
    let edit = json!({ "id": memory.id, "text": "The reader is the board." });
    invoke(&window, "keep_memory", edit).unwrap();
    assert_eq!(texts(&window, json!({})), ["The reader is the board."]);
}

#[test]
fn keep_memory_no_one_saved_fails_on_the_id_field() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let error = invoke(&window, "keep_memory", json!({ "id": 99 }));
    assert_eq!(failure(error), (ErrorCode::MEMORY_NOT_FOUND.0, Some("/id".to_owned())));
}

#[test]
fn remove_memory_takes_it_off_the_list() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let window = console(&daemon);
    let memory = written(&window, "Writer", "The reader is the finance team.");
    invoke(&window, "remove_memory", json!({ "id": memory.id })).unwrap();
    assert_eq!(memories(&window, json!({})), Vec::<MemoryInfo>::new());
}

/// A model that suggests remembering `text`, then answers.
fn suggester(text: &str) -> Reply {
    let calls = vec![call("memory_suggest", json!({ "text": text }))];
    Reply::calls_then_answers(calls, "Noted.")
}

/// A suggestion from Chat waits in Memories until the user keeps it.
#[test]
fn ask_whose_model_suggests_a_memory_leaves_it_waiting_until_keep_memory_keeps_it() {
    let daemon = block_on(TestDaemon::start()).unwrap();
    let (window, _fake) = console_asking(&daemon, suggester("The reader is the finance team."));
    save_playbook(&window, analyst("Analyst", &["memory.suggest"], &[]), None).unwrap();
    asked(&window, &question_for("Analyst")).unwrap();
    let waiting = memories(&window, json!({ "state": "suggested" }));
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    let suggestion = waiting.first().unwrap();
    assert_eq!(suggestion.playbook, "Analyst");
    invoke(&window, "keep_memory", json!({ "id": suggestion.id })).unwrap();
    assert_eq!(memories(&window, json!({ "state": "suggested" })), Vec::<MemoryInfo>::new());
    assert_eq!(texts(&window, json!({ "state": "kept" })), ["The reader is the finance team."]);
}
