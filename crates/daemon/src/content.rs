//! The playbooks and skills Carpathian sends for the levels the person holds. The daemon
//! downloads them at sign-in, when it starts, every hour after and when the person asks, and
//! keeps them in the store, where the person can use them but never change them. It notes where
//! each download stands for `content.status`.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use serde_json::Value;
use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{ContentStatus, PlayKind, PlaySpec, PlaybookSpec, SkillSpec};
use tokio::sync::OwnedMutexGuard;
use tokio::time::MissedTickBehavior;

use crate::carpathian::{CarpathianError, Content, SentPlay, SentPlaybook, SentSkill};
use crate::context::{Shared, lock};
use crate::state::{Held, Sent, StateError};

/// How often the daemon asks Carpathian for its content again.
pub const CONTENT_REFRESH: Duration = Duration::from_hours(1);

/// What a person reads when a download arrived and the store couldn't keep it.
pub const NOT_KEPT: &str =
    "Synevyr couldn't save the playbooks and skills it downloaded. Try again in a moment.";

/// Where the download of Carpathian's content stands. One download runs at a time.
#[derive(Default)]
pub struct Downloads {
    status: Mutex<ContentStatus>,
    running: Arc<tokio::sync::Mutex<()>>,
}

impl Downloads {
    /// Where the download stands now.
    #[must_use]
    pub fn status(&self) -> ContentStatus {
        lock(&self.status).clone()
    }

    /// Notes that nothing is downloaded, as after a sign-out.
    pub fn forget(&self) {
        self.note(ContentStatus::NotDownloaded);
    }

    fn note(&self, status: ContentStatus) {
        *lock(&self.status) = status;
    }
}

/// Downloads the content and keeps it, when the person is signed in and it changed since the
/// last download, noting where the download stands as it goes. A download already running
/// finishes first. A failure is noted, and what was kept before stays.
pub async fn refresh(shared: &Shared) {
    let _running = shared.downloads.running.lock().await;
    download(shared).await;
}

/// Starts a download unless one is running, and answers at once with where it stands.
pub fn start(shared: &Arc<Shared>) -> ContentStatus {
    let Ok(running) = Arc::clone(&shared.downloads.running).try_lock_owned() else {
        return shared.downloads.status();
    };
    shared.downloads.note(ContentStatus::Downloading);
    let held = Arc::clone(shared);
    shared.background.spawn(async move {
        let stopping = held.stopping.clone();
        tokio::select! {
            () = stopping.cancelled() => {}
            () = download_holding(&held, running) => {}
        }
    });
    ContentStatus::Downloading
}

/// Refreshes the content now and every [`CONTENT_REFRESH`] after, until the daemon stops.
pub fn keep_fresh(shared: &Arc<Shared>) {
    let held = Arc::clone(shared);
    shared.background.spawn(async move {
        let stopping = held.stopping.clone();
        tokio::select! {
            () = stopping.cancelled() => {}
            () = every_hour(&held) => {}
        }
    });
}

/// Refreshes the content every [`CONTENT_REFRESH`], starting now.
async fn every_hour(shared: &Shared) {
    let mut every = tokio::time::interval(CONTENT_REFRESH);
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        every.tick().await;
        refresh(shared).await;
    }
}

/// Runs [`download`] while `running` holds the lock that lets one download run at a time.
async fn download_holding(shared: &Shared, running: OwnedMutexGuard<()>) {
    download(shared).await;
    drop(running);
}

/// Downloads and keeps the content, noting the download while it runs and how it ended.
async fn download(shared: &Shared) {
    let status = match shared.account.signed_in().await {
        Ok(false) => ContentStatus::NotDownloaded,
        Ok(true) => {
            shared.downloads.note(ContentStatus::Downloading);
            fetched(shared).await
        }
        Err(error) => failure(&error),
    };
    shared.downloads.note(status);
}

/// Fetches the content and keeps it when it changed, answering with how that ended.
async fn fetched(shared: &Shared) -> ContentStatus {
    let kept = match shared.account.content().await {
        Ok(Some(content)) => keep(shared, content).await,
        Ok(None) => Ok(()),
        Err(CarpathianError::SignedOut) => return ContentStatus::NotDownloaded,
        Err(error) => {
            tracing::warn!(%error, "Synevyr kept the Carpathian content it held");
            return failure(&error);
        }
    };
    let held = match kept {
        Ok(()) => shared.store.carpathian_held().await,
        Err(error) => Err(error),
    };
    match held {
        Ok(Held { playbooks, skills }) => {
            let checked_at = u64::try_from(Timestamp::now().as_second()).unwrap_or(0);
            ContentStatus::UpToDate { playbooks, skills, checked_at }
        }
        Err(error) => {
            tracing::warn!(%error, "Synevyr couldn't keep the Carpathian content");
            ContentStatus::Failed { problem: NOT_KEPT.to_owned() }
        }
    }
}

/// A failed download, in the same words a sign-in or listing that failed the same way reads.
fn failure(error: &CarpathianError) -> ContentStatus {
    ContentStatus::Failed { problem: crate::account_admin::failed(error).message }
}

/// Keeps `content` in place of what Carpathian sent before, leaving out each item that breaks
/// a rule the person's own save follows, and notes its revision.
async fn keep(shared: &Shared, content: Content) -> Result<(), StateError> {
    let Content { revision, playbooks, skills } = content;
    let skills = skills.into_iter().filter_map(skill).collect();
    let playbooks = playbooks.into_iter().filter_map(|sent| playbook(shared, sent)).collect();
    shared.store.keep_carpathian(playbooks, skills).await?;
    shared.account.kept(revision);
    Ok(())
}

/// The skill `sent` holds, checked as a person's save is.
fn skill(sent: SentSkill) -> Option<Sent<SkillSpec>> {
    let SentSkill { level, name, description, category, instructions } = sent;
    let spec = SkillSpec { name, description, category, text: instructions };
    crate::skills::checked(&spec).inspect_err(left_out).ok().map(|item| Sent { level, item })
}

/// The playbook `sent` holds, with its Plays, checked as a person's save is against the tools
/// this daemon offers. It pre-authorizes nothing and names no model.
fn playbook(shared: &Shared, sent: SentPlaybook) -> Option<Sent<PlaybookSpec>> {
    let SentPlaybook { level, name, description, category, instructions, skills, tools, plays } =
        sent;
    let item = plays_of(plays).and_then(|plays| {
        let spec = PlaybookSpec {
            name,
            description,
            category,
            instructions,
            skills,
            tools,
            preauthorized: Vec::new(),
            model: None,
            plays,
        };
        let checked = crate::playbooks::checked(spec, &shared.tools, &HashMap::new(), &[])?;
        let skills = crate::skills::included(&checked.spec.skills)?;
        Ok(PlaybookSpec { skills, ..checked.spec })
    });
    item.inspect_err(left_out).ok().map(|item| Sent { level, item })
}

/// The Plays `sent` holds, each with the kind its text names and whether it runs
/// automatically, or an error at the kind of the first Play whose kind isn't one a Play has.
/// [`crate::playbooks::checked`] then holds them to every rule `playbook.save` does.
fn plays_of(sent: Vec<SentPlay>) -> Result<Vec<PlaySpec>, RpcError> {
    let play = |(at, sent): (usize, SentPlay)| {
        let SentPlay { name, kind, instructions, automatic } = sent;
        let Ok(kind) = serde_json::from_value::<PlayKind>(Value::String(kind)) else {
            let why = format!("{} isn't a kind of Play Synevyr runs.", name.trim());
            return Err(RpcError::invalid_field(&format!("/plays/{at}/kind"), why));
        };
        Ok(PlaySpec { name, kind, instructions, automatic })
    };
    sent.into_iter().enumerate().map(play).collect()
}

/// Logs that an item Carpathian sent was left out, by the code and field at fault alone,
/// since the message quotes what Carpathian sent.
fn left_out(error: &RpcError) {
    let field = error.data.as_ref().and_then(|data| data.get("field")).cloned();
    tracing::warn!(code = ?error.code, ?field, "Synevyr left out an item Carpathian sent");
}
