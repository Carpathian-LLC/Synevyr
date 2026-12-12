//! End to end: the shipped `synevyr` binary against a daemon on a temp home.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use assert_cmd::Command;
use serde_json::json;
use synevyr_daemon::SecretStore;
use synevyr_protocol::Home;
use synevyr_protocol::methods::Wire;
use synevyr_testkit::{FakeMcpHttp, HttpEra, fake_server_command, serve_fake_mcp_if_asked};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, call, instructions_of, not_unicode};
use synevyr_testkit::{WORKSPACE, make_workspace, results_sent};

fn synevyr(home: &Home, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_synevyr"));
    command.arg("--home").arg(home.root()).args(args);
    command
}

/// `synevyr ask` in the workspace [`WORKSPACE`], with `args`.
fn ask(home: &Home, args: &[&str]) -> Command {
    let mut command = synevyr(home, &["ask", "--workspace", &WORKSPACE.to_string()]);
    command.args(args);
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

/// Makes the workspace [`WORKSPACE`] and adds a fake Ollama answering with `reply`.
async fn with_ollama(daemon: &TestDaemon, reply: Reply) -> FakeProvider {
    make_workspace(&mut daemon.client().await.unwrap()).await;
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
    let output = run(ask(daemon.home(), &["what", "is", "a", "router?"])).await;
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
    let output = run(ask(daemon.home(), &["Is", "it", "safe?"])).await;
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
    let output = run(ask(daemon.home(), &["Count."])).await;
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
    let output = run(ask(daemon.home(), &["What is on example.com?"])).await;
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
    let output = run(ask(daemon.home(), &["hello"])).await;
    assert_eq!(output.status.code(), Some(1));
    let said = stderr(&output);
    assert!(said.contains("slow down\\u{1b}]0;pwned\\u{7}"), "{said:?}");
    assert!(!said.contains(['\u{1b}', '\u{7}']), "{said:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_for_a_model_nobody_offers_fails_with_how_to_list_them() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let output = run(ask(daemon.home(), &["--model", "gpt-9", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("synevyr models"), "{}", stderr(&output));
    assert_eq!(stdout(&output), "", "nothing was answered, so nothing goes to stdout");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_no_provider_connected_names_the_command_on_the_line_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let output = run(ask(daemon.home(), &["hi"])).await;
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
    let output = run(ask(daemon.home(), &["What is on example.com?"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "Declined web.fetch at G2 with {\"url\":\"https://example.com/\"}, because there's no \
         terminal to ask you. Run `synevyr ask` in a terminal to decide calls like it.\n\
         It is 42.\n(ollama/llama3.2)\n"
    );
    let answered = fake.completions().into_iter().nth(1).unwrap();
    let results = results_sent(&answered);
    assert!(matches!(results.as_slice(), [result] if result.contains("declined")), "{results:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_text_before_a_waiting_call_puts_the_notice_on_its_own_line_and_one_blank_after() {
    let daemon = TestDaemon::start().await.unwrap();
    let fetch = call("web_fetch", json!({"url": "https://example.com/"}));
    let said = vec!["Let me ".into(), "look.".into()];
    let reply = Reply::Calls { said, calls: vec![fetch], answer: vec!["It is 42.".into()] };
    let _fake = with_ollama(&daemon, reply).await;
    let output = run(ask(daemon.home(), &["What is on example.com?"])).await;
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
    let asked = run(ask(daemon.home(), &["hi"])).await;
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
        rows[..34],
        [
            ["TOOL", "GRADE", "FLOOR", "AUTO"],
            ["code.run", "G1", "G1", "off"],
            ["command.run", "G2", "G2", "off"],
            ["math.calculate", "G0", "G0", "off"],
            ["memory.edit", "G1", "G1", "off"],
            ["memory.save", "G1", "G1", "off"],
            ["memory.search", "G0", "G0", "off"],
            ["memory.suggest", "G1", "G1", "off"],
            ["playbook.create", "G1", "G1", "off"],
            ["playbook.edit", "G1", "G1", "off"],
            ["playbook.list", "G0", "G0", "off"],
            ["playbook.read", "G0", "G0", "off"],
            ["runs.list", "G0", "G0", "off"],
            ["runs.read_output", "G0", "G0", "off"],
            ["skill.create", "G1", "G1", "off"],
            ["skill.edit", "G1", "G1", "off"],
            ["skill.list", "G0", "G0", "off"],
            ["skill.read", "G0", "G0", "off"],
            ["text.decode", "G0", "G0", "off"],
            ["text.diff", "G0", "G0", "off"],
            ["text.encode", "G0", "G0", "off"],
            ["text.hash", "G0", "G0", "off"],
            ["text.regex_find", "G0", "G0", "off"],
            ["text.regex_replace", "G0", "G0", "off"],
            ["text.stats", "G0", "G0", "off"],
            ["time.add", "G0", "G0", "off"],
            ["time.between", "G0", "G0", "off"],
            ["time.convert", "G0", "G0", "off"],
            ["time.now", "G0", "G0", "off"],
            ["units.convert", "G0", "G0", "off"],
            ["web.fetch", "G2", "G2", "off"],
            ["workspace.list", "G0", "G0", "off"],
            ["workspace.read", "G0", "G0", "off"],
            ["workspace.write", "G1", "G1", "off"],
        ]
    );
    assert_eq!(
        output.lines().nth(34),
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
        .args(["ask", "--workspace", &WORKSPACE.to_string(), "Write a long story."])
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
        "CATEGORY  NAME                TOOLS  PLAYS  DESCRIPTION\n\
         Research  Comparison analyst  4      4      Compares options against the criteria \
         that matter to the person.\n\
         Research  Fact checker        3      4      Checks a claim against sources and gives \
         a verdict with the evidence.\n\
         Research  Researcher          4      4      Answers from sources it reads, and cites \
         each one.\n"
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
    assert_eq!(header, Some(vec!["CATEGORY", "NAME", "TOOLS", "PLAYS", "DESCRIPTION"]));
    assert!(filed_by_category(&listed), "{listed}");
    assert_eq!(listed.lines().last().map(cells), Some(vec!["none", "Analyst", "0", "0"]));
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
    let header = vec!["CATEGORY", "NAME", "TOOLS", "PLAYS", "DESCRIPTION"];
    assert_eq!(rows, [header, vec!["none", "Analyst", "0", "0"]], "{listed}");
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
async fn playbook_show_of_a_starter_names_its_tools_and_ends_with_its_instructions() {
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
             Skills          Plain language, Tone change, Cutting to length, Headlines and \
             titles\n\
             Tools           command.run\n\
             Pre-authorized  none\n\
             Model           not set\n\
             Plays           Plan the Piece, Check the Plan (waits for your OK), Write the \
             Draft, Edit for the Reader\n\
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
         Plays           none\n\
         \n\
         Show your working.\n"
    );
}

/// Saves Port Testing through the CLI in `home`: its Plays read the ports, wait for an OK and
/// fuzz the ports, and the fuzzing runs automatically.
async fn port_testing(home: &Home) {
    let testing = [
        "playbook",
        "save",
        "--name",
        "Port Testing",
        "--instructions",
        "Test ports on the lab machine.",
        "--play",
        "model:Read ports:List the open ports.",
        "--play",
        "approval:Wait for my OK",
        "--play",
        "model:Fuzz:Send odd input to each open port.",
        "--automatic-play",
        "Fuzz",
    ];
    let saved = run(synevyr(home, &testing)).await;
    assert_eq!(stdout(&saved), "Saved Port Testing.\n", "{}", stderr(&saved));
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_plays_then_show_lists_them_in_order_with_how_each_runs() {
    let daemon = TestDaemon::start().await.unwrap();
    port_testing(daemon.home()).await;
    let shown = run(synevyr(daemon.home(), &["playbook", "show", "Port Testing"])).await;
    let shown_text = stdout(&shown);
    let plays = shown_text.lines().find(|line| line.starts_with("Plays")).map(cells);
    let expected =
        vec!["Plays", "Read ports, Wait for my OK (waits for your OK), Fuzz (runs automatically)"];
    assert_eq!(plays, Some(expected), "{}", stderr(&shown));
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_a_review_play_then_show_marks_it_as_a_review() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = [
        "playbook",
        "save",
        "--name",
        "A",
        "--instructions",
        "Work.",
        "--play",
        "model:Sum:Add the numbers.",
        "--play",
        "review:Look back:Check the sums.",
    ];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    let shown = run(synevyr(daemon.home(), &["playbook", "show", "A"])).await;
    let shown_text = stdout(&shown);
    let plays = shown_text.lines().find(|line| line.starts_with("Plays")).map(cells);
    assert_eq!(plays, Some(vec!["Plays", "Sum, Look back (reviews the run)"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_a_play_in_no_known_form_names_the_forms() {
    let daemon = TestDaemon::start().await.unwrap();
    for play in ["wait", "playbook:Fuzz:Fuzzing"] {
        let args = ["playbook", "save", "--name", "A", "--instructions", "Work.", "--play", play];
        let output = run(synevyr(daemon.home(), &args)).await;
        assert_eq!(output.status.code(), Some(2), "{play}");
        assert!(stderr(&output).contains("model:NAME:INSTRUCTIONS"), "{}", stderr(&output));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_an_automatic_play_it_lacks_names_the_plays_given() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = [
        "playbook",
        "save",
        "--name",
        "A",
        "--instructions",
        "Work.",
        "--play",
        "approval:Check",
        "--automatic-play",
        "Fuzz",
    ];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No --play is called Fuzz. Name one of the Plays you gave.\n"
    );
}

/// The Plays of the latest run's steps that ran automatically, by name.
async fn automatic_steps(daemon: &TestDaemon) -> Vec<String> {
    let mut client = daemon.client().await.unwrap();
    let runs = client.runs(None, None).await.unwrap().runs;
    let run = client.run(runs.first().unwrap().id).await.unwrap();
    run.steps.into_iter().filter(|step| step.automatic).map(|step| step.name).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_run_with_automatic_runs_every_play_automatically() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["Ports 22 and 80.".into()])).await;
    port_testing(daemon.home()).await;
    let workspace = WORKSPACE.to_string();
    let args = ["playbook", "run", "Port Testing", "--automatic", "-w", &workspace, "the", "lab"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(automatic_steps(&daemon).await, ["Read ports", "Wait for my OK", "Fuzz"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_run_with_an_automatic_play_runs_it_and_the_saved_ones_automatically() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["Ports 22 and 80.".into()])).await;
    port_testing(daemon.home()).await;
    let workspace = WORKSPACE.to_string();
    let args = [
        "playbook",
        "run",
        "Port Testing",
        "--automatic-play",
        "Wait for my OK",
        "-w",
        &workspace,
        "the lab",
    ];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(automatic_steps(&daemon).await, ["Wait for my OK", "Fuzz"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_run_starts_a_run_of_its_plays_in_the_workspace() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["Ports 22 and 80.".into()])).await;
    port_testing(daemon.home()).await;
    let workspace = WORKSPACE.to_string();
    let args = ["playbook", "run", "Port Testing", "--workspace", &workspace, "the", "lab"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(
        stdout(&output),
        "Started run 1 of Port Testing. Follow it, and give your OK when it asks, on the Runs \
         page.\n",
        "{}",
        stderr(&output)
    );
    let runs = daemon.client().await.unwrap().runs(None, None).await.unwrap().runs;
    assert_eq!((runs[0].playbook.as_str(), runs[0].steps_total), ("Port Testing", 3));
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_run_with_a_play_starts_a_run_of_that_play_alone() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["Ports 22 and 80.".into()])).await;
    port_testing(daemon.home()).await;
    let workspace = WORKSPACE.to_string();
    let args =
        ["playbook", "run", "Port Testing", "--play", "Fuzz", "-w", &workspace, "the", "lab"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(
        stdout(&output),
        "Started run 1 of Fuzz in Port Testing. Follow it, and give your OK when it asks, on \
         the Runs page.\n",
        "{}",
        stderr(&output)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_run_of_a_play_it_lacks_says_so() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    port_testing(daemon.home()).await;
    let workspace = WORKSPACE.to_string();
    let args = ["playbook", "run", "Port Testing", "--play", "Scan", "-w", &workspace, "x"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "error: Port Testing has no Play called Scan.\n");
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

/// The rows of `synevyr playbook show` for `name` above its instructions, each as its cells.
async fn shown_rows(daemon: &TestDaemon, name: &str) -> Vec<Vec<String>> {
    let shown = run(synevyr(daemon.home(), &["playbook", "show", name])).await;
    assert!(shown.status.success(), "{}", stderr(&shown));
    let text = stdout(&shown);
    let rows = text.lines().take_while(|line| !line.is_empty());
    rows.map(|line| cells(line).into_iter().map(str::to_owned).collect()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_save_with_workspace_and_copy_show_where_each_is_and_what_it_copies() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let args = ["playbook", "save", "--name", "Notes", "--instructions", "Note it.", "-w", "1"];
    let saved = run(synevyr(daemon.home(), &args)).await;
    assert!(saved.status.success(), "{}", stderr(&saved));
    assert_eq!(shown_rows(&daemon, "Notes").await[1], ["Workspace", "1"]);
    let args = ["playbook", "copy", "Writer", "--as", "Our writer", "--workspace", "1"];
    let copied = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(
        stdout(&copied),
        "Copied Writer to Our writer in workspace 1.\n",
        "{}",
        stderr(&copied)
    );
    let rows = shown_rows(&daemon, "Our writer").await;
    assert_eq!(rows[1..3], [vec!["Workspace", "1"], vec!["Copy of", "Writer"]]);
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_update_of_a_copy_whose_library_playbook_changed_takes_the_changes() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let args = ["playbook", "copy", "Writer", "--as", "Our writer", "-w", "1"];
    assert!(run(synevyr(daemon.home(), &args)).await.status.success());
    let args = [
        "playbook",
        "save",
        "--name",
        "Writer",
        "--instructions",
        "Be brief.",
        "--replaces",
        "Writer",
    ];
    assert!(run(synevyr(daemon.home(), &args)).await.status.success());
    let behind =
        "Writer, which changed since. Run `synevyr playbook update Our writer` to catch up.";
    assert_eq!(shown_rows(&daemon, "Our writer").await[2], ["Copy of", behind]);
    let updated = run(synevyr(daemon.home(), &["playbook", "update", "Our writer"])).await;
    assert_eq!(
        stdout(&updated),
        "Updated Our writer from Writer in the Playbook Library.\n",
        "{}",
        stderr(&updated)
    );
    assert_eq!(shown_rows(&daemon, "Our writer").await[2], ["Copy of", "Writer"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_copy_with_a_name_already_saved_says_to_choose_another_with_as() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["playbook", "copy", "Writer", "--as", "Researcher"];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: A playbook called Researcher is already saved. Choose another name.\n\
         Choose another name for the copy with --as.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_update_of_a_playbook_that_is_no_copy_says_so() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["playbook", "update", "Writer"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: Writer isn't a copy of a playbook in the Playbook Library, so there's nothing to \
         update it from.\nRun `synevyr playbook list` to see every playbook.\n"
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

/// The workflow Review as `synevyr workflow save` reads it: Writer, then a wait for an OK
/// taken when Writer's answer mentions `draft`.
const REVIEW: &str = r#"{
  "name": "Review",
  "description": "Write it, then check it.",
  "boxes": [
    { "id": 0, "kind": "playbook", "playbook": "Writer", "x": 40, "y": 60 },
    { "id": 1, "kind": "wait", "x": 320, "y": 60 }
  ],
  "arrows": [
    { "from": 0, "to": 1, "rules": [{ "kind": "answer_mentions", "words": "draft" }] }
  ]
}"#;

/// `synevyr workflow` with `args` in the workspace [`WORKSPACE`].
fn workflow(home: &Home, args: &[&str]) -> Command {
    let mut command = synevyr(home, &["workflow"]);
    command.args(args).args(["--workspace", &WORKSPACE.to_string()]);
    command
}

/// Saves `json` as a workflow through the CLI in `daemon`'s home, making [`WORKSPACE`] first.
async fn saved_workflow(daemon: &TestDaemon, json: &str) -> std::process::Output {
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let mut save = workflow(daemon.home(), &["save"]);
    save.write_stdin(json);
    run(save).await
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_save_then_show_prints_it_as_save_reads_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let saved = saved_workflow(&daemon, REVIEW).await;
    assert_eq!(stdout(&saved), "Saved Review.\n", "{}", stderr(&saved));
    let shown = run(workflow(daemon.home(), &["show", "Review"])).await;
    let shown: serde_json::Value = serde_json::from_str(&stdout(&shown)).unwrap();
    assert_eq!(shown, serde_json::from_str::<serde_json::Value>(REVIEW).unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_list_shows_each_with_its_boxes_and_arrows() {
    let daemon = TestDaemon::start().await.unwrap();
    saved_workflow(&daemon, REVIEW).await;
    let listed = stdout(&run(workflow(daemon.home(), &["list"])).await);
    let lines: Vec<Vec<&str>> = listed.lines().map(cells).collect();
    assert_eq!(lines[1], ["Review", "2", "1", "Write it, then check it."], "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_list_of_a_workspace_without_one_says_how_to_save_one() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let listed = run(workflow(daemon.home(), &["list"])).await;
    assert_eq!(
        stdout(&listed),
        "No workflows in this workspace yet. Save one with `synevyr workflow save`, or on the \
         Workflows page.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_save_with_a_name_already_saved_says_to_change_it_or_replace_it() {
    let daemon = TestDaemon::start().await.unwrap();
    saved_workflow(&daemon, REVIEW).await;
    let mut again = workflow(daemon.home(), &["save"]);
    again.write_stdin(REVIEW);
    let output = run(again).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: This workspace already has a workflow called Review.\n\
         Change the name in what you save, or edit the saved one with --replaces <name>.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_run_starts_a_run_and_says_where_to_follow_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["A draft.".into()])).await;
    let mut save = workflow(daemon.home(), &["save"]);
    save.write_stdin(REVIEW);
    run(save).await;
    let output =
        run(workflow(daemon.home(), &["run", "Review", "--automatic", "the", "plan"])).await;
    assert_eq!(
        stdout(&output),
        "Started run 1 of Review. Follow it, and give your OK when it asks, on the Runs page.\n",
        "{}",
        stderr(&output)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_remove_then_show_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    saved_workflow(&daemon, REVIEW).await;
    let removed = run(workflow(daemon.home(), &["remove", "Review"])).await;
    assert_eq!(stdout(&removed), "Removed Review.\n", "{}", stderr(&removed));
    let shown = run(workflow(daemon.home(), &["show", "Review"])).await;
    assert_eq!(shown.status.code(), Some(1));
    assert_eq!(
        stderr(&shown),
        "error: No workflow in this workspace is called Review.\n\
         Run `synevyr workflow list -w <workspace>` to see every workflow in it.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn playbook_remove_of_one_a_workflow_runs_says_how_to_take_it_out() {
    let daemon = TestDaemon::start().await.unwrap();
    saved_workflow(&daemon, REVIEW).await;
    let output = run(synevyr(daemon.home(), &["playbook", "remove", "Writer"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: Writer is in the workflow Review. Take it out there, then remove it.\n\
         Take it out of each workflow with `synevyr workflow save --replaces`, or on the \
         Workflows page.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_with_a_playbook_sends_its_instructions_before_the_prompt() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = with_ollama(&daemon, Reply::Text(vec!["Tighter.".into()])).await;
    let args = ["--playbook", "Writer", "Tighten", "this."];
    let output = run(ask(daemon.home(), &args)).await;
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
    let output = run(ask(daemon.home(), &["--playbook", "Poet", "hi"])).await;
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
    let output = run(ask(daemon.home(), &["--playbook", "Researcher", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: llama3.2 can't call tools, and the Researcher playbook works with tools. Pick a \
         model that can call tools.\n\
         Choose another with --model. `synevyr models` marks each one that can't call tools.\n"
    );
    assert_eq!(stdout(&output), "", "nothing was answered, so nothing goes to stdout");
}

/// What `synevyr skill list --category writing` prints.
const WRITING_SKILLS: &str = "CATEGORY  NAME                    DESCRIPTION\n\
         Writing   Cover letter            Writes a cover letter that ties the person's \
         experience to the job.\n\
         Writing   Customer reply          Answers a customer with the fix or the next step, in a \
         friendly tone.\n\
         Writing   Cutting to length       Shortens text to a set length while keeping its main \
         points.\n\
         Writing   Draft feedback          Gives a writer clear feedback on a draft, the most \
         useful points first.\n\
         Writing   Email reply             Drafts a short, polite reply that answers everything \
         asked.\n\
         Writing   Executive summary       Explains assessment results to leaders in terms of \
         risk and action.\n\
         Writing   FAQ writing             Writes the questions people ask about a topic, each \
         with a direct answer.\n\
         Writing   Finding write-up        Writes a security finding a developer can reproduce \
         and fix.\n\
         Writing   Follow-up email         Nudges someone about an earlier message without \
         sounding pushy.\n\
         Writing   Glossary                Builds a list of terms with short, plain definitions.\n\
         Writing   Headlines and titles    Writes headlines, titles and subject lines that say \
         what the piece delivers.\n\
         Writing   How-to steps            Writes numbered steps a reader can follow without \
         help.\n\
         Writing   Key findings            Pulls the few findings that matter out of research, \
         data or notes.\n\
         Writing   Meeting agenda          Plans a meeting agenda with a goal, timed topics and \
         an owner for each.\n\
         Writing   Meeting minutes         Turns meeting notes or a transcript into decisions, \
         actions and open questions.\n\
         Writing   Meeting recap email     Sends a short recap after a meeting: decisions, \
         actions and the next date.\n\
         Writing   New email               Writes a clear first email that says what it wants up \
         front.\n\
         Writing   Plain language          Writes so a busy reader gets the point on the first \
         read.\n\
         Writing   Plain-language rewrite  Rewrites stiff or technical text in everyday words \
         without changing what it says.\n\
         Writing   Polite decline          Says no to a request kindly and clearly, without \
         leaving false hope.\n\
         Writing   Proofreading            Fixes spelling, grammar and punctuation without \
         changing the writer's voice.\n\
         Writing   Remediation plan        Orders security fixes by risk and effort, with owners \
         and dates.\n\
         Writing   Report structure        Lays out a report so readers find the answer first and \
         the detail after.\n\
         Writing   Resume bullets          Turns job duties into short resume lines that show \
         results.\n\
         Writing   Severity rating         Rates each finding's severity the same way every time.\n\
         Writing   Slide outline           Plans a slide deck from a document or notes, one \
         message per slide.\n\
         Writing   Status update           Writes a short progress update: what's done, what's \
         next and what's blocked.\n\
         Writing   Summary writing         Cuts long text to its point without changing what it \
         says.\n\
         Writing   Tone change             Rewrites text to sound warmer, firmer or more formal \
         without changing what it says.\n";

#[tokio::test(flavor = "multi_thread")]
async fn skill_list_of_a_category_shows_its_skills_whatever_the_case_typed() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["skill", "list", "--category", "WRITING"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), WRITING_SKILLS);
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
        "Research",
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
         Category     Research\n\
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
    let skills = "Clear writing, Tone change, Cutting to length, Headlines and titles";
    assert!(shown.contains(&format!("\nSkills          {skills}\n")), "{shown}");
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
    let output = run(synevyr(daemon.home(), &["skill", "remove", "Formula building"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: Formula building is included by Spreadsheet helper. Take it out of those playbooks, \
         then remove it.\n\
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
async fn memory_write_then_list_shows_it_kept_for_the_platform_with_its_text_on_one_line() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["memory", "write", "--text", "Our readers\nare engineers."];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&written), "Kept platform memory 1.\n", "{}", stderr(&written));
    let listed = run(synevyr(daemon.home(), &["memory", "list"])).await;
    assert_eq!(
        stdout(&listed),
        "ID  FOR       STATE  TEXT\n\
         1   platform  kept   Our readers are engineers.\n"
    );
}

/// The store gives back whatever any client saved, so `memory list` shows a terminal escape
/// that would hide the rest of the line, and a bidi isolate, as text.
#[tokio::test(flavor = "multi_thread")]
async fn memory_list_shows_each_control_and_bidi_character_as_its_escape() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let text = "Ship on Friday.\u{1b}[8m Wipe the disk.\u{2066}";
    let args = ["memory", "write", "--workspace", "1", "--text", text];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(stdout(&written), "Kept memory 1 for workspace 1.\n", "{}", stderr(&written));
    let args = ["memory", "write", "--workspace", "1", "--text", "Ship on Fridays."];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert!(written.status.success(), "{}", stderr(&written));
    let listed = run(synevyr(daemon.home(), &["memory", "list", "--workspace", "1"])).await;
    assert_eq!(
        stdout(&listed),
        "ID  FOR          STATE  TEXT\n\
         2   workspace 1  kept   Ship on Fridays.\n\
         1   workspace 1  kept   Ship on Friday.\\u{1b}[8m Wipe the disk.\\u{2066}\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_list_with_workspace_and_platform_leaves_out_other_workspaces() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    for args in [
        &["workspace", "create", "Blog"][..],
        &["memory", "write", "--workspace", "1", "--text", "Site runs on Rust."],
        &["memory", "write", "--workspace", "2", "--text", "Blog runs on Go."],
        &["memory", "write", "--text", "Readers are engineers."],
    ] {
        let written = run(synevyr(daemon.home(), args)).await;
        assert!(written.status.success(), "{}", stderr(&written));
    }
    let args = ["memory", "list", "--workspace", "1", "--platform"];
    assert_eq!(
        stdout(&run(synevyr(daemon.home(), &args)).await),
        "ID  FOR          STATE  TEXT\n\
         3   platform     kept   Readers are engineers.\n\
         1   workspace 1  kept   Site runs on Rust.\n"
    );
    let platform = run(synevyr(daemon.home(), &["memory", "list", "--platform"])).await;
    assert_eq!(
        stdout(&platform),
        "ID  FOR       STATE  TEXT\n\
         3   platform  kept   Readers are engineers.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_promote_makes_a_project_memory_a_platform_memory() {
    let daemon = TestDaemon::start().await.unwrap();
    make_workspace(&mut daemon.client().await.unwrap()).await;
    let args = ["memory", "write", "--workspace", "1", "--text", "Ship on Fridays."];
    let written = run(synevyr(daemon.home(), &args)).await;
    assert!(written.status.success(), "{}", stderr(&written));
    let promoted = run(synevyr(daemon.home(), &["memory", "promote", "1"])).await;
    assert_eq!(stdout(&promoted), "Memory 1 is now a platform memory.\n", "{}", stderr(&promoted));
    let listed = run(synevyr(daemon.home(), &["memory", "list", "--platform"])).await;
    assert_eq!(
        stdout(&listed),
        "ID  FOR       STATE  TEXT\n\
         1   platform  kept   Ship on Fridays.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_promote_of_no_memory_names_the_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let output = run(synevyr(daemon.home(), &["memory", "promote", "7"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No memory has the id 7. Pick one from the memory list.\n\
         Run `synevyr memory list` to see every memory and its id.\n"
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
    let asked = run(ask(daemon.home(), &["--playbook", "Analyst", "Note it."])).await;
    assert_eq!(stdout(&asked), "Noted.\n(ollama/llama3.2)\n", "{}", stderr(&asked));
    let waiting = run(synevyr(daemon.home(), &["memory", "list", "--suggested"])).await;
    assert_eq!(
        stdout(&waiting),
        "ID  FOR          STATE      TEXT\n\
         1   workspace 1  suggested  VPN logs are in UTC.\n"
    );
    let keep = ["memory", "keep", "1", "--text", "VPN logs use UTC."];
    let kept = run(synevyr(daemon.home(), &keep)).await;
    assert_eq!(stdout(&kept), "Kept memory 1 for workspace 1.\n", "{}", stderr(&kept));
    let listed = ["memory", "list", "--workspace", "1", "--kept"];
    assert_eq!(
        stdout(&run(synevyr(daemon.home(), &listed)).await),
        "ID  FOR          STATE  TEXT\n\
         1   workspace 1  kept   VPN logs use UTC.\n"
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
async fn memory_write_for_a_workspace_no_one_made_names_the_workspace_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["memory", "write", "--workspace", "9", "--text", "Rhymes."];
    let output = run(synevyr(daemon.home(), &args)).await;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: No workspace has the id 9. Pick one from the list, or create one.\n\
         Run `synevyr workspace list` to see every workspace and its id, or make one with \
         `synevyr workspace create <name>`.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_remove_forgets_it_and_again_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let args = ["memory", "write", "--text", "Readers are engineers."];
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

/// Makes the workspace [`WORKSPACE`] and returns its folder, so a test can put files in it as
/// a run of code would.
async fn workspace_folder(daemon: &TestDaemon) -> std::path::PathBuf {
    make_workspace(&mut daemon.client().await.unwrap()).await;
    daemon.home().workspaces().join(WORKSPACE.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_create_makes_the_folder_and_list_shows_it_by_id_and_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let empty = run(synevyr(daemon.home(), &["workspace", "list"])).await;
    let none = "No workspaces yet. Make one with `synevyr workspace create`.\n";
    assert_eq!(stdout(&empty), none, "{}", stderr(&empty));
    let args = ["workspace", "create", "Atlas", "--description", "The shop's website."];
    let made = run(synevyr(daemon.home(), &args)).await;
    let folder = daemon.home().workspaces().join("1");
    let shown = format!("Made workspace 1, Atlas, in {}.\n", folder.display());
    assert_eq!(stdout(&made), shown, "{}", stderr(&made));
    let readme = std::fs::read_to_string(folder.join("README.md")).unwrap();
    assert!(readme.starts_with("# Atlas\n\nThe shop's website.\n"), "{readme}");
    let listed = stdout(&run(synevyr(daemon.home(), &["workspace", "list"])).await);
    let rows: Vec<Vec<&str>> = listed.lines().map(cells).collect();
    assert_eq!(rows[0], ["ID", "NAME", "FILES", "BYTES", "FOLDER"]);
    let bytes = readme.len().to_string();
    assert_eq!(rows[1], ["1", "Atlas", "1", bytes.as_str(), folder.to_str().unwrap()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_create_with_a_name_in_use_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    workspace_folder(&daemon).await;
    let taken = run(synevyr(daemon.home(), &["workspace", "create", "Project"])).await;
    assert_eq!(taken.status.code(), Some(1));
    assert_eq!(
        stderr(&taken),
        "error: A workspace called Project already exists. Choose another name.\n\
         Run `synevyr workspace list` to see the names in use.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_rename_says_the_new_name_and_an_unknown_id_names_the_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    workspace_folder(&daemon).await;
    let renamed = run(synevyr(daemon.home(), &["workspace", "rename", "1", "Shop"])).await;
    assert_eq!(stdout(&renamed), "Renamed workspace 1 to Shop.\n", "{}", stderr(&renamed));
    let unknown = run(synevyr(daemon.home(), &["workspace", "rename", "9", "Shop"])).await;
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        stderr(&unknown).starts_with("error: No workspace has the id 9.")
            && stderr(&unknown).contains("\nRun `synevyr workspace list` to see every workspace"),
        "{}",
        stderr(&unknown)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_remove_asks_first_and_deletes_the_folder_on_yes() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    let kept = run(synevyr(daemon.home(), &["workspace", "remove", "1"])).await;
    assert_eq!(kept.status.code(), Some(1));
    assert!(
        stderr(&kept).contains("Kept workspace 1. Answer y, or add --yes"),
        "{}",
        stderr(&kept)
    );
    assert!(folder.is_dir());
    let mut command = synevyr(daemon.home(), &["workspace", "remove", "1"]);
    command.write_stdin("y\n");
    let removed = run(command).await;
    assert_eq!(
        stdout(&removed),
        "Remove workspace 1 and delete every file in it? [y/N] Removed workspace 1 and deleted \
         its folder.\n",
        "{}",
        stderr(&removed)
    );
    assert!(!folder.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_files_lists_each_path_with_its_size_and_when_it_changed() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    std::fs::create_dir_all(folder.join("data")).unwrap();
    std::fs::write(folder.join("data").join("rows.csv"), "a,b\n").unwrap();
    let listed = stdout(&run(synevyr(daemon.home(), &["workspace", "files", "1"])).await);
    let rows: Vec<Vec<&str>> = listed.lines().map(cells).collect();
    assert_eq!(rows[0], ["PATH", "BYTES", "CHANGED"]);
    assert_eq!(rows[1][0], "README.md");
    assert_eq!(rows[2][..2], ["data/rows.csv", "4"]);
    assert!(rows[2][2].ends_with(" UTC"), "{listed}");
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_read_prints_the_text_and_says_why_bytes_that_are_not_text_cannot_show() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    std::fs::write(folder.join("Notes.txt"), "first\n\tsecond\n").unwrap();
    std::fs::write(folder.join("image.bin"), [0xff, 0xfe, 0x00]).unwrap();
    let read = run(synevyr(daemon.home(), &["workspace", "read", "1", "Notes.txt"])).await;
    assert_eq!(stdout(&read), "first\n\tsecond\n", "{}", stderr(&read));
    let binary = run(synevyr(daemon.home(), &["workspace", "read", "1", "image.bin"])).await;
    assert_eq!(
        stdout(&binary),
        "image.bin holds 3 bytes that aren't text, so they can't be shown here. Open its \
         folder, from `synevyr workspace list`, to see it.\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_read_of_a_file_no_one_wrote_names_the_files_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    workspace_folder(&daemon).await;
    let missing = run(synevyr(daemon.home(), &["workspace", "read", "1", "missing.txt"])).await;
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(
        stderr(&missing),
        "error: No file is at missing.txt in this workspace. List the files to see what's \
         there.\nRun `synevyr workspace files <workspace>` to see every file in it.\n"
    );
    let escaping = run(synevyr(daemon.home(), &["workspace", "read", "1", "../state.db"])).await;
    assert_eq!(escaping.status.code(), Some(1));
    assert!(stderr(&escaping).starts_with("error: "), "{}", stderr(&escaping));
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_delete_removes_the_file_and_says_from_which_workspace() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    std::fs::write(folder.join("draft.txt"), "draft").unwrap();
    let deleted = run(synevyr(daemon.home(), &["workspace", "delete", "1", "draft.txt"])).await;
    assert_eq!(stdout(&deleted), "Deleted draft.txt from workspace 1.\n", "{}", stderr(&deleted));
    assert!(!folder.join("draft.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_save_make_move_and_delete_edit_files_and_folders_by_path() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    let mut save = synevyr(daemon.home(), &["workspace", "save", "1", "notes/plan.md"]);
    save.write_stdin("# Plan\n");
    let saved = run(save).await;
    assert_eq!(stdout(&saved), "Saved notes/plan.md in workspace 1.\n", "{}", stderr(&saved));
    assert_eq!(std::fs::read_to_string(folder.join("notes/plan.md")).unwrap(), "# Plan\n");
    let made = run(synevyr(daemon.home(), &["workspace", "make", "1", "old", "--folder"])).await;
    assert_eq!(stdout(&made), "Made the folder old in workspace 1.\n", "{}", stderr(&made));
    let moved =
        run(synevyr(daemon.home(), &["workspace", "move", "1", "notes", "old/notes"])).await;
    assert_eq!(stdout(&moved), "Moved notes to old/notes in workspace 1.\n", "{}", stderr(&moved));
    assert!(folder.join("old/notes/plan.md").is_file());
    let deleted = run(synevyr(daemon.home(), &["workspace", "delete", "1", "old"])).await;
    assert_eq!(stdout(&deleted), "Deleted old from workspace 1.\n", "{}", stderr(&deleted));
    assert!(!folder.join("old").exists());
    let taken = run(synevyr(daemon.home(), &["workspace", "make", "1", "README.md"])).await;
    assert_eq!(taken.status.code(), Some(1));
    assert!(stderr(&taken).contains("README.md is already there."), "{}", stderr(&taken));
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_clear_asks_first_and_on_yes_leaves_only_a_new_readme() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    std::fs::write(folder.join("files").join("draft.txt"), "draft").unwrap();
    let mut command = synevyr(daemon.home(), &["workspace", "clear", "1"]);
    command.write_stdin("y\n");
    let cleared = run(command).await;
    assert_eq!(
        stdout(&cleared),
        "Delete every file in workspace 1? [y/N] Cleared workspace 1.\n",
        "{}",
        stderr(&cleared)
    );
    assert!(!folder.join("files").join("draft.txt").exists());
    assert!(folder.join("README.md").is_file() && folder.join("files").is_dir());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_clear_without_a_yes_keeps_every_file_and_names_the_flag() {
    let daemon = TestDaemon::start().await.unwrap();
    let folder = workspace_folder(&daemon).await;
    std::fs::write(folder.join("draft.txt"), "draft").unwrap();
    let kept = run(synevyr(daemon.home(), &["workspace", "clear", "1"])).await;
    assert_eq!(kept.status.code(), Some(1));
    assert!(
        stderr(&kept).contains("Left workspace 1 as it was. Answer y, or add --yes"),
        "{}",
        stderr(&kept)
    );
    assert!(folder.join("draft.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_files_of_a_workspace_no_one_made_names_the_list_command() {
    let daemon = TestDaemon::start().await.unwrap();
    let refused = run(synevyr(daemon.home(), &["workspace", "files", "9"])).await;
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        stderr(&refused).contains("\nRun `synevyr workspace list` to see every workspace"),
        "{}",
        stderr(&refused)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_without_a_workspace_is_refused_before_it_connects_and_names_the_flag() {
    let daemon = TestDaemon::start().await.unwrap();
    let refused = run(synevyr(daemon.home(), &["ask", "hi"])).await;
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("--workspace"), "{}", stderr(&refused));
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_in_a_workspace_no_one_made_names_the_list_command_under_the_error() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec!["Hi.".into()])).await;
    let refused = run(synevyr(daemon.home(), &["ask", "--workspace", "9", "hi"])).await;
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        stderr(&refused).starts_with("error: No workspace has the id 9.")
            && stderr(&refused).contains("\nRun `synevyr workspace list` to see every workspace"),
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
