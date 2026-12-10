//! End to end: the shipped `synevyr` binary against a daemon on a temp home.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use assert_cmd::Command;
use serde_json::json;
use synevyr_daemon::SecretStore;
use synevyr_protocol::Home;
use synevyr_protocol::methods::{SaveWorkflowParams, StepKind, StepSpec, Wire, WorkflowSpec};
use synevyr_testkit::{FakeMcpHttp, HttpEra, fake_server_command, serve_fake_mcp_if_asked};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, call, instructions_of, not_unicode};

fn synevyr(home: &Home, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_synevyr"));
    command.arg("--home").arg(home.root()).args(args);
    command
}

/// Runs the binary off the async runtime, which keeps serving the in-process daemon.
async fn run(mut command: Command) -> std::process::Output {
    tokio::task::spawn_blocking(move || command.output().unwrap()).await.unwrap()
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

async fn with_ollama(daemon: &TestDaemon, reply: Reply) -> FakeProvider {
    let fake = FakeProvider::start(Wire::OpenAi, &["llama3.2"], reply).await.unwrap();
    let added =
        run(synevyr(daemon.home(), &["provider", "add", "ollama", "--url", &fake.base_url()]))
            .await;
    assert!(added.status.success(), "{}", stderr(&added));
    fake
}

/// The instructions of the playbook called `name`, as the daemon holds them, without the skills
/// it includes.
async fn instructions_without_skills(daemon: &TestDaemon, name: &str) -> String {
    let playbooks = daemon.client().await.unwrap().playbooks().await.unwrap().playbooks;
    playbooks.into_iter().find(|info| info.playbook.name == name).unwrap().playbook.instructions
}

#[tokio::test(flavor = "multi_thread")]
async fn status_without_a_daemon_fails_and_says_how_to_start_one() {
    let folder = tempfile::tempdir().unwrap();
    let output = run(synevyr(&Home::at(folder.path()), &["status"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("synevyr daemon"), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn status_reports_version_and_providers() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["status"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let versions = format!(
        "Daemon {} on protocol {},",
        synevyr_daemon::VERSION,
        synevyr_protocol::version::CURRENT
    );
    assert!(stdout(&output).starts_with(&versions), "{}", stdout(&output));
    assert!(stdout(&output).contains("0 provider(s) connected"), "{}", stdout(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_catalog_lists_hosted_and_local_platforms() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = stdout(&run(synevyr(daemon.home(), &["provider", "catalog"])).await);
    for id in [
        "openai",
        "anthropic",
        "gemini",
        "azure-openai",
        "carpathian",
        "ollama",
        "openai-compatible",
    ] {
        assert!(output.lines().any(|line| line.starts_with(id)), "{id} missing from:\n{output}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_add_reads_the_key_from_stdin_and_never_echoes_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake =
        FakeProvider::start(Wire::Anthropic, &["claude-x"], Reply::Text(vec![])).await.unwrap();
    let mut command = synevyr(
        daemon.home(),
        &["provider", "add", "anthropic", "--url", &fake.base_url(), "--key-stdin"],
    );
    command.write_stdin("sk-ant-secret\n");
    let output = run(command).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("claude-x"), "{}", stdout(&output));
    assert!(
        !stdout(&output).contains("sk-ant-secret") && !stderr(&output).contains("sk-ant-secret")
    );
    assert_eq!(
        daemon.secrets().get("provider/anthropic").unwrap().unwrap().expose(),
        "sk-ant-secret"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_add_hosted_platform_with_no_terminal_and_no_key_says_to_pipe_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["provider", "add", "openai"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("--key-stdin"), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_add_a_name_already_connected_says_to_choose_one_with_the_name_flag() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let args = ["provider", "add", "ollama", "--url", &fake.base_url()];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("--name"), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_list_then_remove() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let listed = stdout(&run(synevyr(daemon.home(), &["provider", "list"])).await);
    assert!(listed.lines().any(|line| line.starts_with("ollama")), "{listed}");
    let removed = run(synevyr(daemon.home(), &["provider", "remove", "ollama"])).await;
    assert!(removed.status.success(), "{}", stderr(&removed));
    let after = stdout(&run(synevyr(daemon.home(), &["provider", "list"])).await);
    assert!(after.contains("No providers connected"), "{after}");
}

#[tokio::test(flavor = "multi_thread")]
async fn models_lists_each_model_under_its_provider() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let output = stdout(&run(synevyr(daemon.home(), &["models"])).await);
    assert_eq!(output.trim(), "ollama/llama3.2");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_streams_the_answer_and_names_the_model() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["Rout".into(), "ers route.".into()])).await;
    let output = run(synevyr(daemon.home(), &["ask", "what", "is", "a", "router?"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "Routers route.\n(ollama/llama3.2)\n");
}

/// A model's answer can't clear the screen or reverse a file name: each piece shows a
/// terminal escape, a bidi override and a tag character as text, even split across pieces.
#[tokio::test(flavor = "multi_thread")]
async fn ask_streams_each_control_bidi_and_tag_character_as_its_escape() {
    let daemon = TestDaemon::start().await.unwrap();
    let pieces = vec!["Safe.\u{1b}".into(), "[2J\u{202e}gnp.exe".into(), "\u{e0041}".into()];
    let _fake = with_ollama(&daemon, Reply::Text(pieces)).await;
    let output = run(synevyr(daemon.home(), &["ask", "Is", "it", "safe?"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "Safe.\\u{1b}[2J\\u{202e}gnp.exe\\u{e0041}\n(ollama/llama3.2)\n");
}

/// A reply with Windows line endings prints as lines, even with a line ending split across
/// pieces, while a U+000D alone, which could overwrite a line, shows as its escape, the last one
/// too, since nothing followed it.
#[tokio::test(flavor = "multi_thread")]
async fn ask_writes_a_windows_line_ending_as_it_is_and_a_lone_return_as_its_escape() {
    let daemon = TestDaemon::start().await.unwrap();
    let pieces = vec!["One.\r".into(), "\nTwo.\r\nPaid.\r".into(), "Unpaid.\r".into()];
    let _fake = with_ollama(&daemon, Reply::Text(pieces)).await;
    let output = run(synevyr(daemon.home(), &["ask", "Count."])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "One.\r\nTwo.\r\nPaid.\\u{d}Unpaid.\\u{d}\n(ollama/llama3.2)\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_text_ending_in_a_return_before_a_call_shows_it_as_its_escape_before_the_notice() {
    let daemon = TestDaemon::start().await.unwrap();
    let fetch = call("web_fetch", json!({"url": "https://example.com/"}));
    let said = vec!["Let me look.\r".into()];
    let reply = Reply::Calls { said, calls: vec![fetch], answer: vec!["It is 42.".into()] };
    let _fake = with_ollama(&daemon, reply).await;
    let output = run(synevyr(daemon.home(), &["ask", "What is on example.com?"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let shown = stdout(&output);
    assert!(shown.starts_with("Let me look.\\u{d}\nDeclined web.fetch"), "{shown:?}");
    assert!(!shown.contains('\r'), "{shown:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_refused_by_a_provider_shows_the_terminal_escapes_in_its_reason_as_text() {
    let daemon = TestDaemon::start().await.unwrap();
    let reply = Reply::Status(429, "slow down\u{1b}]0;pwned\u{7}".into());
    let _fake = with_ollama(&daemon, reply).await;
    let output = run(synevyr(daemon.home(), &["ask", "hello"])).await;
    assert_eq!(output.status.code(), Some(1));
    let said = stderr(&output);
    assert!(said.contains("slow down\\u{1b}]0;pwned\\u{7}"), "{said:?}");
    assert!(!said.contains(['\u{1b}', '\u{7}']), "{said:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_for_a_model_nobody_offers_fails_with_how_to_list_them() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let output = run(synevyr(daemon.home(), &["ask", "--model", "gpt-9", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("synevyr models"), "{}", stderr(&output));
    assert_eq!(stdout(&output), "", "nothing was answered, so nothing goes to stdout");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_no_provider_connected_names_the_command_on_the_line_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["ask", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr(&output);
    let hint = stderr.lines().nth(1);
    assert!(hint.is_some_and(|line| line.contains("synevyr provider add")), "{stderr}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_no_terminal_declines_a_waiting_call_says_why_and_the_answer_goes_on() {
    let daemon = TestDaemon::start().await.unwrap();
    let fetch = call("web_fetch", json!({"url": "https://example.com/"}));
    let reply = Reply::calls_then_answers(vec![fetch], "It is 42.");
    let fake = with_ollama(&daemon, reply).await;
    let output = run(synevyr(daemon.home(), &["ask", "What is on example.com?"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "Declined web.fetch at G2 with {\"url\":\"https://example.com/\"}, because there's no \
         terminal to ask you. Run `synevyr ask` in a terminal to decide calls like it.\n\
         It is 42.\n(ollama/llama3.2)\n"
    );
    let answered = fake.completions().into_iter().nth(1).unwrap();
    let result = answered["messages"].as_array().unwrap().last().unwrap().clone();
    assert!(result["content"].as_str().unwrap().contains("declined"), "{result}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_text_before_a_waiting_call_puts_the_notice_on_its_own_line_and_one_blank_after() {
    let daemon = TestDaemon::start().await.unwrap();
    let fetch = call("web_fetch", json!({"url": "https://example.com/"}));
    let said = vec!["Let me ".into(), "look.".into()];
    let reply = Reply::Calls { said, calls: vec![fetch], answer: vec!["It is 42.".into()] };
    let _fake = with_ollama(&daemon, reply).await;
    let output = run(synevyr(daemon.home(), &["ask", "What is on example.com?"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "Let me look.\nDeclined web.fetch at G2 with {\"url\":\"https://example.com/\"}, because \
         there's no terminal to ask you. Run `synevyr ask` in a terminal to decide calls like \
         it.\n\nIt is 42.\n(ollama/llama3.2)\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_and_models_mark_a_model_that_refused_tools() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::RefusesTools(vec!["Hi.".into()])).await;
    let asked = run(synevyr(daemon.home(), &["ask", "hi"])).await;
    assert_eq!(stdout(&asked), "Hi.\n(ollama/llama3.2, no tools)\n", "{}", stderr(&asked));
    let listed = run(synevyr(daemon.home(), &["models"])).await;
    assert_eq!(stdout(&listed), "ollama/llama3.2 (no tools)\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_list_names_every_tool_with_its_grade_floor_and_auto() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = stdout(&run(synevyr(daemon.home(), &["tool", "list"])).await);
    let rows: Vec<Vec<&str>> = output.lines().map(|l| l.split_whitespace().collect()).collect();
    assert_eq!(
        rows[..11],
        [
            ["TOOL", "GRADE", "FLOOR", "AUTO"],
            ["code.run", "G1", "G1", "off"],
            ["math.calculate", "G0", "G0", "off"],
            ["memory.search", "G0", "G0", "off"],
            ["memory.suggest", "G1", "G1", "off"],
            ["runs.read_output", "G0", "G0", "off"],
            ["time.now", "G0", "G0", "off"],
            ["web.fetch", "G2", "G2", "off"],
            ["workspace.list", "G0", "G0", "off"],
            ["workspace.read", "G0", "G0", "off"],
            ["workspace.write", "G1", "G1", "off"],
        ]
    );
    assert_eq!(
        output.lines().nth(11),
        Some("Calls at G2 and G3 wait for you to approve them, unless the tool is on Auto.")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_auto_on_says_its_calls_run_without_asking_and_tool_list_shows_it_at_its_grade() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["tool", "auto", "web.fetch", "on"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "web.fetch is on Auto now. Its calls run without asking, at any grade.\n"
    );
    let listed = stdout(&run(synevyr(daemon.home(), &["tool", "list"])).await);
    let row = listed.lines().find(|line| line.starts_with("web.fetch"));
    let row: Option<Vec<&str>> = row.map(|line| line.split_whitespace().collect());
    assert_eq!(row, Some(vec!["web.fetch", "G2", "G2", "on"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_auto_off_says_the_tool_waits_again_at_its_grade() {
    let daemon = TestDaemon::start().await.unwrap();
    run(synevyr(daemon.home(), &["tool", "auto", "web.fetch", "on"])).await;
    let output = run(synevyr(daemon.home(), &["tool", "auto", "web.fetch", "OFF"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "web.fetch is off Auto now and runs at G2. Its calls wait for you to approve them.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_grade_of_a_tool_on_auto_says_its_calls_still_run_without_asking() {
    let daemon = TestDaemon::start().await.unwrap();
    run(synevyr(daemon.home(), &["tool", "auto", "web.fetch", "on"])).await;
    let output = run(synevyr(daemon.home(), &["tool", "grade", "web.fetch", "G3"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "web.fetch runs at G3 now. It's on Auto, so its calls run without asking.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_auto_of_a_tool_that_does_not_exist_names_the_tool_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["tool", "auto", "files.delete", "on"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: There's no tool named files.delete.\nRun `synevyr tool list` to see every tool.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_grade_raises_a_tool_and_says_its_calls_now_wait() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["tool", "grade", "time.now", "g2"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "time.now runs at G2 now. Its calls wait for you to approve them.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_grade_of_a_tool_that_does_not_exist_names_the_tool_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["tool", "grade", "files.delete", "G3"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: There's no tool named files.delete.\nRun `synevyr tool list` to see every tool.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_grade_below_the_floor_names_the_tool_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["tool", "grade", "web.fetch", "G1"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: web.fetch can't run below G2, the grade it starts at.\n\
         Run `synevyr tool list` to see each tool's floor.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_decide_a_call_that_is_not_waiting_fails_with_the_error_alone() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["tool", "decide", "c-gone-0-0", "--approve"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No tool call c-gone-0-0 is waiting for a decision. It was decided already, or \
         its chat or run stopped.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tool_decide_without_approve_or_decline_is_refused_before_it_connects() {
    let folder = tempfile::tempdir().unwrap();
    let output = run(synevyr(&Home::at(folder.path()), &["tool", "decide", "c-1-0-0"])).await;
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--approve"), "{}", stderr(&output));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn ask_interrupted_mid_answer_reports_it_was_cancelled() {
    use std::io::Read;
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Hold(vec!["The keeper".into()])).await;
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_synevyr"))
        .arg("--home")
        .arg(daemon.home().root())
        .args(["ask", "Write a long story."])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut answer = child.stdout.take().unwrap();
    // The answer pipe stays open to the end, so the command's last line has somewhere to go.
    let (answer, first) = tokio::task::spawn_blocking(move || {
        let mut first = [0_u8; "The keeper".len()];
        answer.read_exact(&mut first).unwrap();
        (answer, first)
    })
    .await
    .unwrap();
    assert_eq!(&first, b"The keeper");
    let interrupted =
        std::process::Command::new("kill").args(["-INT", &child.id().to_string()]).status();
    assert!(interrupted.unwrap().success());
    let output = tokio::task::spawn_blocking(move || child.wait_with_output()).await.unwrap();
    drop(answer);
    assert_eq!(stderr(&output.unwrap()), "error: Cancelled before it finished.\n");
}

// Unix only: the expected path is spelled as the OS reports the working directory, which
// Windows writes in a different form from `canonicalize`.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn relative_home_is_the_folder_it_names_from_any_working_directory() {
    let folder = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let mut relative = Command::new(env!("CARGO_BIN_EXE_synevyr"));
    relative.current_dir(folder.path()).args(["--home", "home", "status"]);
    let absolute = folder.path().canonicalize().unwrap().join("home");
    let mut from_elsewhere = Command::new(env!("CARGO_BIN_EXE_synevyr"));
    from_elsewhere.current_dir(elsewhere.path()).arg("--home").arg(&absolute).arg("status");
    let (relative, from_elsewhere) = (run(relative).await, run(from_elsewhere).await);
    assert_eq!(stderr(&relative), stderr(&from_elsewhere));
}

/// Runs `synevyr daemon` on `home`, checks that it serves, interrupts it, and returns what it
/// printed after its first line.
#[cfg(unix)]
async fn serve_then_interrupt(home: &Home) -> Vec<String> {
    use std::io::{BufRead, BufReader};
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_synevyr"))
        .arg("--home")
        .arg(home.root())
        .arg("daemon")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    assert!(first.starts_with("Synevyr daemon listening on"), "{first}");
    let status = run(synevyr(home, &["status"])).await;
    assert!(status.status.success(), "{}", stderr(&status));
    let interrupted = std::process::Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(interrupted.success());
    let rest: Vec<String> = lines.map(Result::unwrap).collect();
    assert!(child.wait().unwrap().success());
    rest
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn daemon_serves_until_interrupted_then_stops_cleanly() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    let rest = serve_then_interrupt(&home).await;
    assert_eq!(rest.last().map(String::as_str), Some("Stopped."));
    assert!(!home.endpoint().unwrap().exists());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn daemon_writes_that_it_started_to_the_daemon_log_in_its_home() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    serve_then_interrupt(&home).await;
    let log = std::fs::read_to_string(home.daemon_log()).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let started = format!("INFO synevyr_daemon::daemon_log: Synevyr {version} started");
    assert!(log.lines().any(|line| line.ends_with(&started)), "{log}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn daemon_writes_a_warning_from_starting_up_to_the_daemon_log() {
    use synevyr_daemon::state::{IntegrationRow, ServerRow, Store, ToolRow};
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
    serve_then_interrupt(&home).await;
    // A tool a later release builds in, kept from an integration added before it did, which
    // the daemon warns about as it loads the integration.
    let tool =
        ToolRow { name: "fetch".into(), description: String::new(), input_schema: json!({}) };
    let server = ServerRow::Http { host: "example.com".into() };
    let web = IntegrationRow { name: "web".into(), server, tools: vec![tool], last_error: None };
    assert!(Store::open(&home.state_file()).unwrap().insert_integration(web).await.unwrap());
    serve_then_interrupt(&home).await;
    let log = std::fs::read_to_string(home.daemon_log()).unwrap();
    assert!(log.contains("WARN synevyr_daemon::tools::integrated: web.fetch would share"), "{log}");
}

/// The cells of a line `output::columns` printed, which two or more spaces part.
fn cells(line: &str) -> Vec<&str> {
    line.split("  ").map(str::trim).filter(|cell| !cell.is_empty()).collect()
}

/// Whether the rows below a list's header run by category, the uncategorized last, then by
/// name within each category.
fn filed_by_category(listed: &str) -> bool {
    let rows: Vec<Vec<&str>> = listed.lines().skip(1).map(cells).collect();
    rows.is_sorted_by_key(|row| {
        let category = row.first().copied().unwrap_or_default();
        (category == "none", category.to_lowercase(), row.get(1).copied().unwrap_or_default())
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_list_of_a_category_shows_its_playbooks_whatever_the_case_typed() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "list", "--category", " research "];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "CATEGORY  NAME                TOOLS  DESCRIPTION\n\
         Research  Comparison analyst  3      Compares options against the criteria that \
         matter to the person.\n\
         Research  Fact checker        2      Checks a claim against sources and gives a \
         verdict with the evidence.\n\
         Research  Researcher          3      Answers from sources it reads, and cites each \
         one.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_list_files_each_playbook_by_category_with_the_uncategorized_last() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "save", "--name", "Analyst", "--instructions", "Work."];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    let output = run(synevyr(daemon.home(), &["playbook", "list"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let listed = stdout(&output);
    let header = listed.lines().next().map(cells);
    assert_eq!(header, Some(vec!["CATEGORY", "NAME", "TOOLS", "DESCRIPTION"]));
    assert!(filed_by_category(&listed), "{listed}");
    assert_eq!(listed.lines().last().map(cells), Some(vec!["none", "Analyst", "0"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_list_of_a_category_no_playbook_is_in_says_how_to_see_every_playbook() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "list", "--category", "Poetry"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "No playbooks in the category Poetry. Run `synevyr playbook list` to see every \
         playbook.\n"
    );
}

/// The list shows a playbook with no category under `none`, so `--category none` picks it out.
#[tokio::test(flavor = "multi_thread")]
async fn playbook_list_of_the_category_none_shows_the_playbooks_with_no_category() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "save", "--name", "Analyst", "--instructions", "Work."];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    let output = run(synevyr(daemon.home(), &["playbook", "list", "--category", "None"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let listed = stdout(&output);
    let rows: Vec<Vec<&str>> = listed.lines().map(cells).collect();
    let header = vec!["CATEGORY", "NAME", "TOOLS", "DESCRIPTION"];
    assert_eq!(rows, [header, vec!["none", "Analyst", "0"]], "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_list_with_every_playbook_removed_says_how_to_save_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    for info in client.playbooks().await.unwrap().playbooks {
        client.remove_playbook(&info.playbook.name).await.unwrap();
    }
    let output = run(synevyr(daemon.home(), &["playbook", "list"])).await;
    assert_eq!(stdout(&output), "No playbooks saved. Save one with `synevyr playbook save`.\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_show_of_a_starter_with_no_tools_says_none_and_ends_with_its_instructions() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["playbook", "show", "Writer"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let writer = instructions_without_skills(&daemon, "Writer").await;
    assert_eq!(
        stdout(&output),
        format!(
            "Name            Writer\n\
             Description     Drafts, edits and tightens writing for the reader you name.\n\
             Category        Writing\n\
             Skills          Plain language\n\
             Tools           none\n\
             Pre-authorized  none\n\
             Model           not set\n\
             \n\
             {writer}\n"
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_show_of_a_playbook_no_one_saved_names_the_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["playbook", "show", "Poet"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No playbook is called Poet. Run `synevyr playbook list` to see every playbook.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_then_show_prints_it_as_the_daemon_saved_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = [
        "playbook",
        "save",
        "--name",
        " Analyst ",
        "--description",
        "Reads the numbers.",
        "--category",
        " Data ",
        "--instructions",
        "Show your working.",
        "--skill",
        "Source checking",
        "--skill",
        "Plain language",
        "--tool",
        "web.fetch",
        "--tool",
        "math.calculate",
        "--preauthorize",
        "web.fetch",
        "--model",
        "llama3.2",
    ];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&saved), "Saved Analyst.\n", "{}", stderr(&saved));
    let shown = run(synevyr(daemon.home(), &["playbook", "show", "Analyst"])).await;
    assert_eq!(
        stdout(&shown),
        "Name            Analyst\n\
         Description     Reads the numbers.\n\
         Category        Data\n\
         Skills          Source checking, Plain language\n\
         Tools           web.fetch, math.calculate\n\
         Pre-authorized  web.fetch\n\
         Model           llama3.2\n\
         \n\
         Show your working.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_replacing_a_playbook_renames_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let args =
        ["playbook", "save", "--name", "Editor", "--instructions", "Edit.", "--replaces", "Writer"];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&saved), "Saved Editor.\n", "{}", stderr(&saved));
    let listed = stdout(&run(synevyr(daemon.home(), &["playbook", "list"])).await);
    let names: Vec<&str> = listed.lines().skip(1).map(|line| cells(line)[1]).collect();
    assert!(names.contains(&"Editor") && !names.contains(&"Writer"), "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_a_name_already_saved_says_to_choose_another_or_replace_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "save", "--name", "Writer", "--instructions", "Write."];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: A playbook called Writer is already saved. Choose another name.\n\
         Choose another name with --name, or edit the saved one with --replaces <name>.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_a_tool_no_one_can_call_names_the_tool_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "save", "--name", "Cleaner", "--instructions", "Tidy.", "--tool", "x"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: There's no tool named x.\nRun `synevyr tool list` to see every tool.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_remove_deletes_it_and_again_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let removed = run(synevyr(daemon.home(), &["playbook", "remove", "Writer"])).await;
    assert_eq!(stdout(&removed), "Removed Writer.\n", "{}", stderr(&removed));
    let again = run(synevyr(daemon.home(), &["playbook", "remove", "Writer"])).await;
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        stderr(&again),
        "error: No playbook is called Writer. Pick one from the playbook list.\n\
         Run `synevyr playbook list` to see every playbook.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_remove_of_one_a_workflow_uses_says_where_to_change_the_workflow() {
    let daemon = TestDaemon::start().await.unwrap();
    let step = StepSpec {
        name: "Draft".into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Write it.".into(),
        playbook: Some("Writer".into()),
    };
    let workflow =
        WorkflowSpec { name: "review".into(), description: String::new(), steps: vec![step] };
    let params = SaveWorkflowParams { workflow, replaces: None };
    daemon.client().await.unwrap().save_workflow(&params).await.unwrap();
    let output = run(synevyr(daemon.home(), &["playbook", "remove", "Writer"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: Writer is used by a step in review. Pick another playbook for those steps, then \
         remove it.\n\
         Change those workflows in the Synevyr app. The CLI has no workflow commands.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_a_playbook_sends_its_instructions_before_the_prompt() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = with_ollama(&daemon, Reply::Text(vec!["Tighter.".into()])).await;
    let args = ["ask", "--playbook", "Writer", "Tighten", "this."];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&output), "Tighter.\n(ollama/llama3.2)\n", "{}", stderr(&output));
    let asked = fake.completions().into_iter().next().unwrap();
    let messages = asked["messages"].as_array().unwrap().clone();
    let system = instructions_of(&mut daemon.client().await.unwrap(), "Writer").await;
    let sent: Vec<(&str, &str)> = messages
        .iter()
        .map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap()))
        .collect();
    assert_eq!(sent, [("system", system.as_str()), ("user", "Tighten this.")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_a_playbook_no_one_saved_names_the_playbook_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let output = run(synevyr(daemon.home(), &["ask", "--playbook", "Poet", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No playbook is called Poet. Pick one from the playbook list.\n\
         Run `synevyr playbook list` to see every playbook.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_a_playbook_that_has_tools_and_a_model_that_cannot_call_them_says_to_pick_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::RefusesTools(vec!["Hi.".into()])).await;
    let output = run(synevyr(daemon.home(), &["ask", "--playbook", "Researcher", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: llama3.2 can't call tools, and the Researcher playbook works with tools. Pick a \
         model that can call tools.\n\
         Choose another with --model. `synevyr models` marks each one that can't call tools.\n"
    );
    assert_eq!(stdout(&output), "", "nothing was answered, so nothing goes to stdout");
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_list_of_a_category_shows_its_skills_whatever_the_case_typed() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["skill", "list", "--category", "WRITING"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "CATEGORY  NAME               DESCRIPTION\n\
         Writing   Executive summary  Explains assessment results to leaders in terms of risk and \
         action.\n\
         Writing   Finding write-up   Writes a security finding a developer can reproduce and fix.\n\
         Writing   How-to steps       Writes numbered steps a reader can follow without help.\n\
         Writing   Plain language     Writes so a busy reader gets the point on the first read.\n\
         Writing   Remediation plan   Orders security fixes by risk and effort, with owners and \
         dates.\n\
         Writing   Severity rating    Rates each finding's severity the same way every time.\n\
         Writing   Summary writing    Cuts long text to its point without changing what it says.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_list_files_each_skill_by_category_with_the_uncategorized_last() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["skill", "save", "--name", "Log reading", "--text", "Newest first."];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    let output = run(synevyr(daemon.home(), &["skill", "list"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let listed = stdout(&output);
    let header = listed.lines().next().map(cells);
    assert_eq!(header, Some(vec!["CATEGORY", "NAME", "DESCRIPTION"]));
    assert!(filed_by_category(&listed), "{listed}");
    assert_eq!(listed.lines().last().map(cells), Some(vec!["none", "Log reading"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_list_of_a_category_no_skill_is_in_says_how_to_see_every_skill() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["skill", "list", "--category", "Poetry"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "No skills in the category Poetry. Run `synevyr skill list` to see every skill.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_save_then_show_prints_it_as_the_daemon_saved_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = [
        "skill",
        "save",
        "--name",
        " Log reading ",
        "--description",
        "Reads auth logs.",
        "--category",
        "Defense",
        "--text",
        "Read the newest lines first.",
    ];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&saved), "Saved Log reading.\n", "{}", stderr(&saved));
    let shown = run(synevyr(daemon.home(), &["skill", "show", "Log reading"])).await;
    assert_eq!(
        stdout(&shown),
        "Name         Log reading\n\
         Description  Reads auth logs.\n\
         Category     Defense\n\
         \n\
         Read the newest lines first.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_show_of_a_skill_no_one_saved_names_the_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["skill", "show", "Poetry"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No skill is called Poetry. Run `synevyr skill list` to see every skill.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_save_replacing_a_skill_renames_it_and_the_playbooks_that_include_it_follow() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = [
        "skill",
        "save",
        "--name",
        "Clear writing",
        "--text",
        "Be clear.",
        "--replaces",
        "Plain language",
    ];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&saved), "Saved Clear writing.\n", "{}", stderr(&saved));
    let shown = stdout(&run(synevyr(daemon.home(), &["playbook", "show", "Writer"])).await);
    assert!(shown.contains("\nSkills          Clear writing\n"), "{shown}");
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_save_with_a_name_already_saved_says_to_choose_another_or_replace_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["skill", "save", "--name", "Plain language", "--text", "Write."];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: A skill called Plain language is already saved. Choose another name.\n\
         Choose another name with --name, or edit the saved one with --replaces <name>.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_remove_of_one_a_playbook_includes_names_the_playbook_and_how_to_take_it_out() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["skill", "remove", "Phishing triage"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: Phishing triage is included by Blue team. Take it out of those playbooks, then \
         remove it.\n\
         Run `synevyr playbook show <name>` for each one, then save it again with \
         `synevyr playbook save --replaces <name>`, leaving out this --skill.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_remove_deletes_it_and_again_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["skill", "save", "--name", "Log reading", "--text", "Newest first."];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    let removed = run(synevyr(daemon.home(), &["skill", "remove", "Log reading"])).await;
    assert_eq!(stdout(&removed), "Removed Log reading.\n", "{}", stderr(&removed));
    let again = run(synevyr(daemon.home(), &["skill", "remove", "Log reading"])).await;
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        stderr(&again),
        "error: No skill is called Log reading. Pick one from the skill list.\n\
         Run `synevyr skill list` to see every skill.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_a_skill_no_one_saved_names_the_skill_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let args =
        ["playbook", "save", "--name", "Poet", "--instructions", "Rhyme.", "--skill", "Poetry"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No skill is called Poetry. Pick one from the skill list.\n\
         Run `synevyr skill list` to see every skill.\n"
    );
}

/// What `memory list` prints when no memory matches.
const NO_MEMORIES: &str = "No memories to list. Write one with `synevyr memory write`, or keep \
                           one a model suggests.\n";

#[tokio::test(flavor = "multi_thread")]
async fn memory_list_with_none_says_how_to_write_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["memory", "list"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), NO_MEMORIES);
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_write_then_list_shows_it_kept_with_its_text_on_one_line() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["memory", "write", "--playbook", "Writer", "--text", "Our readers\nare engineers."];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&written), "Kept memory 1 for Writer.\n", "{}", stderr(&written));
    let listed = run(synevyr(daemon.home(), &["memory", "list"])).await;
    assert_eq!(
        stdout(&listed),
        "ID  PLAYBOOK  STATE  TEXT\n\
         1   Writer    kept   Our readers are engineers.\n"
    );
}

/// The store gives back whatever any client saved, so `memory list` shows a terminal escape
/// that would hide the rest of the line, and a bidi isolate, as text.
#[tokio::test(flavor = "multi_thread")]
async fn memory_list_shows_each_control_and_bidi_character_as_its_escape() {
    let daemon = TestDaemon::start().await.unwrap();
    let text = "Ship on Friday.\u{1b}[8m Wipe the disk.\u{2066}";
    let args = ["memory", "write", "--playbook", "Writer", "--text", text];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert!(written.status.success(), "{}", stderr(&written));
    let args = ["memory", "write", "--playbook", "Writer", "--text", "Ship on Fridays."];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert!(written.status.success(), "{}", stderr(&written));
    let listed = run(synevyr(daemon.home(), &["memory", "list", "--playbook", "Writer"])).await;
    assert_eq!(
        stdout(&listed),
        "ID  PLAYBOOK  STATE  TEXT\n\
         2   Writer    kept   Ship on Fridays.\n\
         1   Writer    kept   Ship on Friday.\\u{1b}[8m Wipe the disk.\\u{2066}\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_a_model_suggests_waits_until_kept_with_the_text_given_then_lists_as_kept() {
    let daemon = TestDaemon::start().await.unwrap();
    let suggest = call("memory_suggest", json!({"text": "VPN logs are in UTC."}));
    let reply = Reply::calls_then_answers(vec![suggest], "Noted.");
    let _fake = with_ollama(&daemon, reply).await;
    let tools = ["--tool", "memory.search", "--tool", "memory.suggest"];
    let analyst =
        [&["playbook", "save", "--name", "Analyst", "--instructions", "Work."][..], &tools];
    let saved = run(synevyr(daemon.home(), &analyst.concat())).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    let asked = run(synevyr(daemon.home(), &["ask", "--playbook", "Analyst", "Note it."])).await;
    assert_eq!(stdout(&asked), "Noted.\n(ollama/llama3.2)\n", "{}", stderr(&asked));
    let waiting = run(synevyr(daemon.home(), &["memory", "list", "--suggested"])).await;
    assert_eq!(
        stdout(&waiting),
        "ID  PLAYBOOK  STATE      TEXT\n\
         1   Analyst   suggested  VPN logs are in UTC.\n"
    );
    let keep = ["memory", "keep", "1", "--text", "VPN logs use UTC."];
    let kept = run(synevyr(daemon.home(), &keep)).await;
    assert_eq!(stdout(&kept), "Kept memory 1 for Analyst.\n", "{}", stderr(&kept));
    let listed = ["memory", "list", "--playbook", "Analyst", "--kept"];
    assert_eq!(
        stdout(&run(synevyr(daemon.home(), &listed)).await),
        "ID  PLAYBOOK  STATE  TEXT\n\
         1   Analyst   kept   VPN logs use UTC.\n"
    );
    let none = run(synevyr(daemon.home(), &["memory", "list", "--suggested"])).await;
    assert_eq!(stdout(&none), NO_MEMORIES);
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_list_with_both_suggested_and_kept_is_refused_before_it_connects() {
    let folder = tempfile::tempdir().unwrap();
    let args = ["memory", "list", "--suggested", "--kept"];
    let output = run(synevyr(&Home::at(folder.path()), &args)).await;
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--kept"), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_write_for_a_playbook_no_one_saved_names_the_playbook_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["memory", "write", "--playbook", "Poet", "--text", "Rhymes."];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No playbook is called Poet. Pick one from the playbook list.\n\
         Run `synevyr playbook list` to see every playbook.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_remove_forgets_it_and_again_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["memory", "write", "--playbook", "Writer", "--text", "Readers are engineers."];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert!(written.status.success(), "{}", stderr(&written));
    let removed = run(synevyr(daemon.home(), &["memory", "remove", "1"])).await;
    assert_eq!(stdout(&removed), "Removed memory 1.\n", "{}", stderr(&removed));
    assert_eq!(stdout(&run(synevyr(daemon.home(), &["memory", "list"])).await), NO_MEMORIES);
    let again = run(synevyr(daemon.home(), &["memory", "remove", "1"])).await;
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        stderr(&again),
        "error: No memory has the id 1. Pick one from the memory list.\n\
         Run `synevyr memory list` to see every memory and its id.\n"
    );
}

/// The folder of the workspace of `playbook`, or the general one, as `workspace.list` gives
/// it, made so a test can put files in it as a run of code would.
async fn workspace_folder(daemon: &TestDaemon, playbook: Option<&str>) -> std::path::PathBuf {
    let workspaces = daemon.client().await.unwrap().workspaces().await.unwrap().workspaces;
    let found = workspaces.into_iter().find(|w| w.playbook.as_deref() == playbook).unwrap();
    std::fs::create_dir_all(&found.folder).unwrap();
    found.folder.into()
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_list_shows_the_general_workspace_first_then_each_playbooks() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon, None).await;
    std::fs::write(folder.join("notes.txt"), "two words").unwrap();
    let listed = run(synevyr(daemon.home(), &["workspace", "list"])).await;
    let shown = stdout(&listed);
    let rows: Vec<Vec<&str>> = shown.lines().map(cells).collect();
    assert_eq!(rows[0], ["PLAYBOOK", "FILES", "BYTES", "FOLDER"], "{}", stderr(&listed));
    assert_eq!(rows[1], ["(no playbook)", "1", "9", folder.to_str().unwrap()]);
    let playbooks = daemon.client().await.unwrap().playbooks().await.unwrap().playbooks;
    let named: Vec<String> = playbooks.into_iter().map(|info| info.playbook.name).collect();
    let shown_named: Vec<&str> = rows[2..].iter().map(|row| row[0]).collect();
    assert_eq!(shown_named, named);
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_files_lists_each_path_with_its_size_and_when_it_changed() {
    let daemon = TestDaemon::start().await.unwrap();
    let empty = run(synevyr(daemon.home(), &["workspace", "files"])).await;
    assert_eq!(stdout(&empty), "No files are in the general workspace.\n", "{}", stderr(&empty));
    let folder = workspace_folder(&daemon, None).await;
    std::fs::create_dir_all(folder.join("data")).unwrap();
    std::fs::write(folder.join("data").join("rows.csv"), "a,b\n").unwrap();
    let listed = stdout(&run(synevyr(daemon.home(), &["workspace", "files"])).await);
    let rows: Vec<Vec<&str>> = listed.lines().map(cells).collect();
    assert_eq!(rows[0], ["PATH", "BYTES", "CHANGED"]);
    assert_eq!(rows[1][..2], ["data/rows.csv", "4"]);
    assert!(rows[1][2].ends_with(" UTC"), "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_read_prints_the_text_and_says_why_bytes_that_are_not_text_cannot_show() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon, None).await;
    std::fs::write(folder.join("Notes.txt"), "first\n\tsecond\n").unwrap();
    std::fs::write(folder.join("image.bin"), [0xff, 0xfe, 0x00]).unwrap();
    let read = run(synevyr(daemon.home(), &["workspace", "read", "Notes.txt"])).await;
    assert_eq!(stdout(&read), "first\n\tsecond\n", "{}", stderr(&read));
    let binary = run(synevyr(daemon.home(), &["workspace", "read", "image.bin"])).await;
    assert_eq!(
        stdout(&binary),
        "image.bin holds 3 bytes that aren't text, so they can't be shown here. Open its \
         folder, from `synevyr workspace list`, to see it.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_read_of_a_file_no_one_wrote_names_the_files_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let missing = run(synevyr(daemon.home(), &["workspace", "read", "missing.txt"])).await;
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(
        stderr(&missing),
        "error: No file is at missing.txt in this workspace. List the files to see what's \
         there.\nRun `synevyr workspace files`, with the same --playbook, to see every file \
         in it.\n"
    );
    let escaping = run(synevyr(daemon.home(), &["workspace", "read", "../state.db"])).await;
    assert_eq!(escaping.status.code(), Some(1));
    assert!(stderr(&escaping).starts_with("error: "), "{}", stderr(&escaping));
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_delete_removes_the_file_and_says_from_which_workspace() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon, None).await;
    std::fs::write(folder.join("draft.txt"), "draft").unwrap();
    let deleted = run(synevyr(daemon.home(), &["workspace", "delete", "draft.txt"])).await;
    assert_eq!(
        stdout(&deleted),
        "Deleted draft.txt from the general workspace.\n",
        "{}",
        stderr(&deleted)
    );
    assert!(!folder.join("draft.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_clear_of_a_playbook_empties_its_workspace_and_keeps_the_general_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let playbooks = daemon.client().await.unwrap().playbooks().await.unwrap().playbooks;
    let name = playbooks.into_iter().next().unwrap().playbook.name;
    let own = workspace_folder(&daemon, Some(&name)).await;
    std::fs::write(own.join("result.txt"), "42").unwrap();
    let general = workspace_folder(&daemon, None).await;
    std::fs::write(general.join("kept.txt"), "kept").unwrap();
    let args = ["workspace", "clear", "--playbook", &name, "--yes"];
    let cleared = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&cleared), format!("Cleared {name}'s workspace.\n"), "{}", stderr(&cleared));
    let files = run(synevyr(daemon.home(), &["workspace", "files", "--playbook", &name])).await;
    assert_eq!(stdout(&files), format!("No files are in {name}'s workspace.\n"));
    assert!(general.join("kept.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_clear_asks_first_and_clears_on_yes() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon, None).await;
    std::fs::write(folder.join("draft.txt"), "draft").unwrap();
    let mut command = synevyr(daemon.home(), &["workspace", "clear"]);
    command.write_stdin("y\n");
    let cleared = run(command).await;
    assert_eq!(
        stdout(&cleared),
        "Delete every file in the general workspace? [y/N] Cleared the general workspace.\n",
        "{}",
        stderr(&cleared)
    );
    assert!(!folder.join("draft.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_clear_without_a_yes_keeps_every_file_and_names_the_flag() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon, None).await;
    std::fs::write(folder.join("draft.txt"), "draft").unwrap();
    let kept = run(synevyr(daemon.home(), &["workspace", "clear"])).await;
    assert_eq!(kept.status.code(), Some(1));
    assert!(
        stderr(&kept).contains("Left the general workspace as it was. Answer y, or add --yes"),
        "{}",
        stderr(&kept)
    );
    assert!(folder.join("draft.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_files_of_a_playbook_no_one_saved_names_the_playbook_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["workspace", "files", "--playbook", "Nobody"];
    let refused = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        stderr(&refused).ends_with("\nRun `synevyr playbook list` to see every playbook.\n"),
        "{}",
        stderr(&refused)
    );
}

/// The test a copy of this binary runs to become the fake MCP server.
const MCP_ENTRY: &str = "fake_server_entry_without_scenario_returns";
/// An environment value distinctive enough that finding it in any output means it leaked.
const MCP_TOKEN: &str = "token-3f9e1b7c";
/// A remote server's key, likewise.
const MCP_KEY: &str = "key-81d2c6a0e4";

/// The entry point of the fake MCP server. In a normal run it returns at once and passes.
#[test]
fn fake_server_entry_without_scenario_returns() {
    serve_fake_mcp_if_asked();
}

/// This test binary, which runs as the fake MCP server.
fn fake_program() -> std::path::PathBuf {
    fake_server_command(MCP_ENTRY).unwrap().program
}

/// The words after `synevyr` that add the fake MCP server as `name`, starting it as `program`,
/// with an `--env` for each of `env` too.
fn add_local_args(name: &str, program: &str, env: &[&str]) -> Vec<String> {
    let fake = fake_server_command(MCP_ENTRY).unwrap();
    let mut args: Vec<String> = ["integration", "add", "--name", name].map(str::to_owned).into();
    for (variable, value) in fake.env {
        args.extend(["--env".to_owned(), format!("{variable}={value}")]);
    }
    for item in env {
        args.extend(["--env".to_owned(), (*item).to_owned()]);
    }
    args.extend(["--".to_owned(), program.to_owned()]);
    args.extend(fake.args);
    args
}

fn words(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

/// Adds the fake MCP server as `name` by its full path.
async fn with_local(daemon: &TestDaemon, name: &str) {
    let program = fake_program().to_string_lossy().into_owned();
    let added = run(synevyr(daemon.home(), &words(&add_local_args(name, &program, &[])))).await;
    assert!(added.status.success(), "{}", stderr(&added));
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_finds_the_program_on_the_path_takes_a_bare_env_from_the_shell_and_grades_its_tools()
 {
    let daemon = TestDaemon::start().await.unwrap();
    let program = fake_program();
    let file_name = program.file_name().unwrap().to_string_lossy().into_owned();
    let mut command =
        synevyr(daemon.home(), &words(&add_local_args("docs", &file_name, &["TOKEN"])));
    command.env("PATH", program.parent().unwrap()).env("TOKEN", MCP_TOKEN);
    let output = run(command).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let said = stdout(&output);
    let staged = "Connecting to the server.\nListing its tools.\nConnected docs with 3 tool(s):\n";
    assert!(said.starts_with(staged), "{said}");
    assert!(said.contains("\n  docs.echo  G3\n"), "{said}");
    assert!(said.ends_with("Change a tool's grade with `synevyr tool grade`.\n"), "{said}");
    assert!(!said.contains(MCP_TOKEN) && !stderr(&output).contains(MCP_TOKEN));
    let kept = daemon.secrets().get("integration/docs/env/TOKEN").unwrap().unwrap();
    assert_eq!(kept.expose(), MCP_TOKEN);
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_takes_an_env_value_whole_after_its_first_equals_sign() {
    let daemon = TestDaemon::start().await.unwrap();
    let program = fake_program().to_string_lossy().into_owned();
    let args = add_local_args("docs", &program, &["QUERY=a=b"]);
    let output = run(synevyr(daemon.home(), &words(&args))).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let kept = daemon.secrets().get("integration/docs/env/QUERY").unwrap().unwrap();
    assert_eq!(kept.expose(), "a=b");
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_with_an_env_given_twice_says_to_keep_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let program = fake_program().to_string_lossy().into_owned();
    let args = add_local_args("docs", &program, &["TOKEN=a", "TOKEN"]);
    let mut command = synevyr(daemon.home(), &words(&args));
    command.env("TOKEN", MCP_TOKEN);
    let output = run(command).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: TOKEN is given more than once. Keep one.\n\
         Give each variable as --env NAME=VALUE.\n"
    );
}

/// The name is refused for what it is, as the daemon would refuse it, not looked up first.
#[tokio::test(flavor = "multi_thread")]
async fn integration_add_with_a_bare_env_name_no_program_can_read_says_what_names_are() {
    let daemon = TestDaemon::start().await.unwrap();
    let program = fake_program().to_string_lossy().into_owned();
    let args = add_local_args("docs", &program, &["MY-TOKEN"]);
    let mut command = synevyr(daemon.home(), &words(&args));
    command.env_remove("MY-TOKEN");
    let output = run(command).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: \"MY-TOKEN\" can't name an environment variable. Use letters, digits and \
         underscores, starting with a letter or an underscore.\n\
         Give each variable as --env NAME=VALUE.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_of_a_bare_env_set_to_invalid_text_says_so() {
    let daemon = TestDaemon::start().await.unwrap();
    let program = fake_program().to_string_lossy().into_owned();
    let mut command = synevyr(daemon.home(), &words(&add_local_args("docs", &program, &["TOKEN"])));
    command.env("TOKEN", not_unicode());
    let output = run(command).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: TOKEN is set in your shell, but not to valid text. Change it there, or give its \
         value.\nGive each variable as --env NAME=VALUE.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_of_a_program_not_on_the_path_says_to_give_its_full_path() {
    let daemon = TestDaemon::start().await.unwrap();
    let empty = tempfile::tempdir().unwrap();
    let mut command = synevyr(daemon.home(), &words(&add_local_args("docs", "files-server", &[])));
    command.env("PATH", empty.path());
    let output = run(command).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No program called files-server is on your PATH. Give its full path.\n\
         Give the program and its arguments after --.\n"
    );
}

/// A terminal runs `deps/server` from the folder the command was typed in, and so does the CLI.
#[tokio::test(flavor = "multi_thread")]
async fn integration_add_of_a_relative_program_path_starts_it_from_the_working_folder() {
    let daemon = TestDaemon::start().await.unwrap();
    let program = fake_program();
    let (folder, file_name) = (program.parent().unwrap(), program.file_name().unwrap());
    let relative = std::path::Path::new(folder.file_name().unwrap()).join(file_name);
    let args = add_local_args("docs", relative.to_str().unwrap(), &[]);
    let mut command = synevyr(daemon.home(), &words(&args));
    command.current_dir(folder.parent().unwrap());
    let output = run(command).await;
    assert!(output.status.success(), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_without_a_server_is_refused_before_it_connects() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path());
    let output = run(synevyr(&home, &["integration", "add", "--name", "docs"])).await;
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("--url"), "{}", stderr(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_of_a_remote_server_reads_the_key_from_stdin_and_never_echoes_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let args = ["integration", "add", "--name", "web", "--url", &fake.url(), "--key-stdin"];
    let mut command = synevyr(daemon.home(), &args);
    command.write_stdin(format!("{MCP_KEY}\n"));
    let output = run(command).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Connected web with"), "{}", stdout(&output));
    assert!(!stdout(&output).contains(MCP_KEY) && !stderr(&output).contains(MCP_KEY));
    let bearer = format!("Bearer {MCP_KEY}");
    assert!(fake.visits().iter().all(|visit| visit.headers.get("authorization") == Some(&bearer)));
    let kept = daemon.secrets().get("integration/web/key").unwrap().unwrap();
    assert_eq!(kept.expose(), MCP_KEY);
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_of_a_server_that_refuses_the_key_names_both_key_flags_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeMcpHttp::start(HttpEra::Refusing(401)).await.unwrap();
    let args = ["integration", "add", "--name", "web", "--url", &fake.url(), "--key-stdin"];
    let mut command = synevyr(daemon.home(), &args);
    command.write_stdin(format!("{MCP_KEY}\n"));
    let output = run(command).await;
    assert_eq!(output.status.code(), Some(1));
    let said = stderr(&output);
    let hint =
        "\nType the key at a hidden prompt with --ask-key, or pipe it in with --key-stdin.\n";
    assert!(said.starts_with("error: ") && said.ends_with(hint), "{said}");
    assert!(!said.contains(MCP_KEY), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_add_of_a_name_already_connected_says_to_choose_another_or_remove_it() {
    let daemon = TestDaemon::start().await.unwrap();
    with_local(&daemon, "docs").await;
    let program = fake_program().to_string_lossy().into_owned();
    let output = run(synevyr(daemon.home(), &words(&add_local_args("docs", &program, &[])))).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: An integration called docs is already connected. Give this one another name.\n\
         Choose another name with --name, or run `synevyr integration remove <name>` first.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_list_with_none_says_how_to_add_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["integration", "list"])).await;
    assert_eq!(
        stdout(&output),
        "No integrations. Connect an MCP server with `synevyr integration add`.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_list_shows_each_with_its_kind_server_and_tool_count_and_why_one_failed() {
    let daemon = TestDaemon::start().await.unwrap();
    with_local(&daemon, "docs").await;
    let fake = FakeMcpHttp::start(HttpEra::Legacy).await.unwrap();
    let url = fake.url();
    let added =
        run(synevyr(daemon.home(), &["integration", "add", "--name", "web", "--url", &url]));
    assert!(added.await.status.success());
    drop(fake);
    let refreshed = run(synevyr(daemon.home(), &["integration", "refresh", "web"])).await;
    assert_eq!(refreshed.status.code(), Some(1));
    let listed = stdout(&run(synevyr(daemon.home(), &["integration", "list"])).await);
    let row = |name: &str| listed.lines().find(|line| line.starts_with(name)).unwrap_or_default();
    let file_name = fake_program().file_name().unwrap().to_string_lossy().into_owned();
    let docs: Vec<&str> = row("docs ").split_whitespace().collect();
    assert_eq!(docs, ["docs", "local", file_name.as_str(), "3"], "{listed}");
    let web: Vec<&str> = row("web ").split_whitespace().collect();
    assert_eq!(web.get(1..3), Some(["remote", "127.0.0.1"].as_slice()), "{listed}");
    assert!(listed.contains("\nweb failed last time: "), "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_refresh_connects_again_and_grades_its_tools() {
    let daemon = TestDaemon::start().await.unwrap();
    with_local(&daemon, "docs").await;
    let output = run(synevyr(daemon.home(), &["integration", "refresh", "docs"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let staged = "Connecting to the server.\nListing its tools.\nRefreshed docs with 3 tool(s):\n";
    assert!(stdout(&output).starts_with(staged), "{}", stdout(&output));
}

#[tokio::test(flavor = "multi_thread")]
async fn integration_remove_disconnects_it_and_again_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    with_local(&daemon, "docs").await;
    let output = run(synevyr(daemon.home(), &["integration", "remove", "docs"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "Disconnected docs and deleted its tools and secrets.\n");
    let again = run(synevyr(daemon.home(), &["integration", "remove", "docs"])).await;
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        stderr(&again),
        "error: No integration is called docs.\n\
         Run `synevyr integration list` to see every integration.\n"
    );
}
