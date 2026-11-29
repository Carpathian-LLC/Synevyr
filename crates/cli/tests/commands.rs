//! End to end: the shipped `synevyr` binary against a daemon on a temp home.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use assert_cmd::Command;
use synevyr_daemon::SecretStore;
use synevyr_protocol::Home;
use synevyr_protocol::methods::Wire;
use synevyr_testkit::{FakeProvider, Reply, TestDaemon};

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

#[tokio::test(flavor = "multi_thread")]
async fn ask_for_a_model_nobody_offers_fails_with_how_to_list_them() {
    let daemon = TestDaemon::start().await.unwrap();
    let _fake = with_ollama(&daemon, Reply::Text(vec![])).await;
    let output = run(synevyr(daemon.home(), &["ask", "--model", "gpt-9", "hi"])).await;
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("synevyr models"), "{}", stderr(&output));
    assert_eq!(stdout(&output), "", "nothing was answered, so nothing goes to stdout");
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

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn daemon_serves_until_interrupted_then_stops_cleanly() {
    use std::io::{BufRead, BufReader};
    let folder = tempfile::tempdir().unwrap();
    let home = Home::at(folder.path().join("home"));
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
    let status = run(synevyr(&home, &["status"])).await;
    assert!(status.status.success(), "{}", stderr(&status));
    let interrupted = std::process::Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(interrupted.success());
    let rest: Vec<String> = lines.map(Result::unwrap).collect();
    assert!(child.wait().unwrap().success());
    assert_eq!(rest.last().map(String::as_str), Some("Stopped."));
    assert!(!home.endpoint().unwrap().exists());
}
