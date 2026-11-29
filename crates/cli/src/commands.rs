//! What each command does. Every one except `daemon` connects, makes its calls, and prints.

use std::io::{BufRead, IsTerminal};
use std::sync::Arc;

use anyhow::{Context, bail};
use synevyr_client::Client;
use synevyr_daemon::{Daemon, KeychainStore};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{AddProviderParams, ChatMessage, CompleteParams, Role};

use crate::output;

/// How this program names itself to the daemon.
const CLIENT: &str = concat!("synevyr-cli/", env!("CARGO_PKG_VERSION"));

async fn connect(home: &Home) -> anyhow::Result<Client> {
    Ok(Client::connect(home, CLIENT).await?)
}

/// `synevyr daemon`: serves until Ctrl-C.
pub async fn daemon(home: &Home) -> anyhow::Result<()> {
    let daemon = Daemon::bind(home, Arc::new(KeychainStore::for_home(home))).await?;
    output::line(&format!("Synevyr daemon listening on {}", daemon.endpoint().display()));
    output::line("Press Ctrl-C to stop.");
    daemon.run(stop_signal()).await?;
    output::line("Stopped.");
    Ok(())
}

/// `synevyr status`.
pub async fn status(home: &Home) -> anyhow::Result<()> {
    let status = connect(home).await?.status().await?;
    output::line(&format!(
        "Daemon {} on protocol {}, up {}s, {} provider(s) connected.",
        status.daemon, status.protocol, status.uptime_seconds, status.providers
    ));
    Ok(())
}

/// `synevyr provider catalog`.
pub async fn catalog(home: &Home) -> anyhow::Result<()> {
    let entries = connect(home).await?.catalog().await?.entries;
    let mut rows = vec![vec!["PLATFORM".into(), "NAME".into(), "KEY".into(), "ADDRESS".into()]];
    rows.extend(entries.into_iter().map(|entry| {
        let key = if entry.needs_key { "required" } else { "optional" };
        let address =
            if entry.base_url.is_empty() { "pass --url".to_owned() } else { entry.base_url };
        vec![entry.id, entry.label, key.to_owned(), address]
    }));
    output::columns(&rows);
    Ok(())
}

/// `synevyr provider add`. A hosted platform's key comes from a hidden prompt, or from
/// standard input with `--key-stdin`, never from the command line where `ps` would show it.
pub async fn add_provider(
    home: &Home,
    platform: String,
    name: Option<String>,
    url: Option<String>,
    key_stdin: bool,
) -> anyhow::Result<()> {
    let mut client = connect(home).await?;
    let entries = client.catalog().await?.entries;
    let entry = entries.iter().find(|e| e.id == platform);
    let api_key = match (key_stdin, entry) {
        (true, _) => Some(read_stdin_line()?),
        (false, Some(entry)) if entry.needs_key => Some(prompt_key(&entry.label)?),
        (false, _) => None,
    };
    let params = AddProviderParams { catalog: platform, name, base_url: url, api_key };
    let info = client.add_provider(&params).await?;
    output::line(&format!("Connected {} with {} model(s):", info.name, info.models.len()));
    for model in &info.models {
        output::line(&format!("  {model}"));
    }
    Ok(())
}

/// `synevyr provider list`.
pub async fn providers(home: &Home) -> anyhow::Result<()> {
    let providers = connect(home).await?.providers().await?.providers;
    if providers.is_empty() {
        output::line("No providers connected. Run `synevyr provider catalog` to pick one.");
        return Ok(());
    }
    let mut rows = vec![vec!["NAME".into(), "PLATFORM".into(), "MODELS".into(), "ADDRESS".into()]];
    rows.extend(
        providers
            .into_iter()
            .map(|p| vec![p.name, p.catalog, p.models.len().to_string(), p.base_url]),
    );
    output::columns(&rows);
    Ok(())
}

/// `synevyr provider remove`.
pub async fn remove_provider(home: &Home, name: &str) -> anyhow::Result<()> {
    connect(home).await?.remove_provider(name).await?;
    output::line(&format!("Disconnected {name} and deleted its key."));
    Ok(())
}

/// `synevyr models`.
pub async fn models(home: &Home) -> anyhow::Result<()> {
    let listed = connect(home).await?.models().await?;
    if listed.models.is_empty() && listed.unreachable.is_empty() {
        output::line("No models yet. Connect a provider with `synevyr provider add`.");
    }
    for model in &listed.models {
        output::line(&format!("{}/{}", model.provider, model.id));
    }
    for failure in &listed.unreachable {
        output::line(&format!("{} did not answer: {}", failure.provider, failure.reason));
    }
    Ok(())
}

/// `synevyr ask`: streams the answer, then names the model that gave it.
pub async fn ask(home: &Home, model: Option<String>, prompt: &str) -> anyhow::Result<()> {
    let mut client = connect(home).await?;
    let params = CompleteParams {
        model,
        messages: vec![ChatMessage { role: Role::User, content: prompt.to_owned() }],
    };
    let mut printed = false;
    let on_piece = |piece: &str| {
        printed = true;
        output::piece(piece);
    };
    let answer = client.complete(&params, on_piece, stop_signal()).await;
    // Ends the streamed line, so an error or the model's name starts on a line of its own.
    if printed {
        output::line("");
    }
    let answer = answer?;
    output::line(&format!("({}/{})", answer.provider, answer.model));
    Ok(())
}

/// Resolves on Ctrl-C. If the handler can't be installed it never resolves, so a broken
/// signal never cancels work by itself.
async fn stop_signal() {
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}

fn read_stdin_line() -> anyhow::Result<String> {
    let mut key = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut key)
        .context("could not read the key from standard input")?;
    Ok(key.trim().to_owned())
}

fn prompt_key(label: &str) -> anyhow::Result<String> {
    if !std::io::stdin().is_terminal() {
        bail!("{label} needs an API key. Pipe it in with --key-stdin.");
    }
    Ok(rpassword::prompt_password(format!("API key for {label}: "))?)
}
