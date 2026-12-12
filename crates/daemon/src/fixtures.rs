//! What the daemon's unit tests share: its shared state over a store in memory, and the
//! playbooks they save.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use synevyr_protocol::methods::{PlayKind, PlaySpec, PlaybookSpec, StepKind};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::account::Account;
use crate::carpathian::{Carpathian, Issuer};
use crate::connect::Connect;
use crate::content::Downloads;
use crate::context::Shared;
use crate::engine::Engine;
use crate::model_log::ModelLog;
use crate::session::Chats;
use crate::state::Store;
use crate::tools::{Gate, Registry};
use crate::{DaemonError, MemoryStore, SecretStore};

/// A port on this machine where nothing listens, so a unit test that reaches for Carpathian
/// is refused at once and never touches the network. Port 1 is reserved.
pub(crate) const NOWHERE: u16 = 1;

/// Shared state over a store in memory, writing its model log into `folder`.
///
/// # Errors
///
/// Fails when the store can't be opened or the HTTP client can't be built.
pub(crate) fn shared_in(folder: &Path) -> Result<Arc<Shared>, DaemonError> {
    let background = TaskTracker::new();
    let secrets: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let http = crate::providers::http_client().map_err(DaemonError::Http)?;
    Ok(Arc::new(Shared {
        store: Store::in_memory()?,
        account: signed_out(http.clone(), Arc::clone(&secrets)),
        downloads: Downloads::default(),
        connect: Connect::new(nowhere(http.clone()), Arc::clone(&secrets)),
        secrets,
        http,
        model_log: ModelLog::new(folder.join("model-calls.jsonl"), background.clone()),
        started: Instant::now(),
        engine: Engine::default(),
        tools: Registry::default(),
        gate: Gate::default(),
        chats: Chats::default(),
        stopping: CancellationToken::new(),
        background,
    }))
}

/// An account that never signed in and can't reach Carpathian, so it holds only the levels
/// anyone holds.
///
/// # Errors
///
/// Fails when the HTTP client can't be built.
pub(crate) fn signed_out_account() -> Result<Account, DaemonError> {
    let http = crate::providers::http_client().map_err(DaemonError::Http)?;
    Ok(signed_out(http, Arc::new(MemoryStore::default())))
}

fn signed_out(http: reqwest::Client, secrets: Arc<dyn SecretStore>) -> Account {
    Account::new(nowhere(http), secrets)
}

/// A Carpathian client for a port where nothing listens.
fn nowhere(http: reqwest::Client) -> Carpathian {
    Carpathian::new(http, Issuer::on_this_machine(NOWHERE))
}

/// A playbook called `name` in the category "Testing", with `tools` and the `preauthorized`
/// ones among them, and no Plays.
pub(crate) fn playbook(name: &str, tools: &[&str], preauthorized: &[&str]) -> PlaybookSpec {
    PlaybookSpec {
        name: name.into(),
        description: format!("{name} things"),
        category: "Testing".into(),
        instructions: format!("Be a {name}."),
        skills: vec![],
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        preauthorized: preauthorized.iter().map(|tool| (*tool).to_owned()).collect(),
        model: None,
        plays: vec![],
    }
}

/// A playbook called `name` with a Play for each of `plays`, in order: a model Play told to
/// "Do" its name, a wait for approval, or a review of the run so far.
pub(crate) fn spec(name: &str, plays: &[(&str, StepKind)]) -> PlaybookSpec {
    let play = |(play, kind): &(&str, StepKind)| match kind {
        StepKind::Model => PlaySpec {
            name: (*play).into(),
            kind: PlayKind::Model,
            instructions: format!("Do {play}"),
            automatic: false,
        },
        StepKind::Approval => PlaySpec {
            name: (*play).into(),
            kind: PlayKind::Approval,
            instructions: String::new(),
            automatic: false,
        },
        StepKind::Review => PlaySpec {
            name: (*play).into(),
            kind: PlayKind::Review,
            instructions: String::new(),
            automatic: false,
        },
    };
    PlaybookSpec { plays: plays.iter().map(play).collect(), ..playbook(name, &[], &[]) }
}

/// Words in capitals that shout at a model, matched whole and with case.
const SHOUTED: [&str; 9] = [
    "IMPORTANT",
    "MUST",
    "CRITICAL",
    "NEVER",
    "ALWAYS",
    "ESSENTIAL",
    "REQUIRED",
    "MANDATORY",
    "WARNING",
];

/// Phrases that push a model harder or script its thinking, matched without case. Text a
/// model reads says what good work looks like and when it's finished instead.
const RITUALS: [&str; 22] = [
    "think step by step",
    "step-by-step reasoning",
    "reason step by step",
    "let's think",
    "take a deep breath",
    "double-check",
    "double check",
    "triple-check",
    "check your work",
    "verify your work",
    "review your work",
    "check your answer",
    "before you answer, think",
    "very important",
    "extremely important",
    "absolutely",
    "crucial",
    "under no circumstances",
    "at all costs",
    "you must",
    "you are an expert",
    "you're an expert",
];

/// The shouted words and ritual phrases in `text`, which a test of model-facing text expects
/// to be none.
pub(crate) fn boosters(text: &str) -> Vec<&'static str> {
    let words: BTreeSet<&str> = text.split(|letter: char| !letter.is_alphabetic()).collect();
    let lower = text.to_lowercase();
    let shouted = SHOUTED.into_iter().filter(|word| words.contains(word));
    shouted.chain(RITUALS.into_iter().filter(|phrase| lower.contains(phrase))).collect()
}
