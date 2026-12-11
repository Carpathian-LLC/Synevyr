//! The person's Carpathian account as the daemon holds it: the refresh token in the OS
//! keychain, and the access token, account, levels and entitlements in memory. Nothing here
//! reaches SQLite, a log line or a protocol reply but the account's name and email and the
//! levels.

#[cfg(test)]
pub(crate) mod tests;

use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use synevyr_protocol::methods::{AccessResult, AccountInfo, AccountResult, ApplyParams, LevelInfo};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::access::{Decision, Ladder, Level, fresh};
use crate::carpathian::{Carpathian, CarpathianError, Content, Entitlements, SCOPE};
use crate::context::lock;
use crate::login::{Login, Session};
use crate::secrets::{Secret, SecretStore};

/// The keychain account the refresh token is kept under.
pub const REFRESH: &str = "carpathian/refresh";

/// The person's Carpathian account.
pub struct Account {
    login: Login,
    /// What a listing reads without waiting on the network.
    known: Mutex<Known>,
}

/// Levels and entitlements, with when each was fetched.
struct Known {
    ladder: Ladder,
    levels_fetched: Option<Instant>,
    entitlements: Option<Entitlements>,
    fetched: Option<Instant>,
    /// The revision of the content last kept, sent back so Carpathian answers 304 while
    /// nothing changed.
    revision: Option<String>,
}

impl Account {
    /// An account talking to `carpathian`, keeping its refresh token in `secrets`. It gates
    /// with the proposed ladder until Carpathian's own arrives.
    #[must_use]
    pub fn new(carpathian: Carpathian, secrets: Arc<dyn SecretStore>) -> Self {
        let known = Known {
            ladder: Ladder::proposed(),
            levels_fetched: None,
            entitlements: None,
            fetched: None,
            revision: None,
        };
        Self { login: Login::new(carpathian, secrets, REFRESH, SCOPE), known: Mutex::new(known) }
    }

    /// Signs in through the browser, handing the address to open to `show`, then keeps the
    /// refresh token and fetches the levels and entitlements.
    ///
    /// # Errors
    ///
    /// Fails as the sign-in does, when the keychain refuses, or when the fetch fails.
    pub async fn sign_in(
        &self,
        show: impl FnOnce(String) + Send,
        cancel: &CancellationToken,
    ) -> Result<AccountInfo, CarpathianError> {
        self.login.sign_in(show, cancel).await?;
        self.forget();
        let mut session = self.login.session().await;
        Ok(self.fetch(&mut session).await?.account)
    }

    /// Signs out: revokes the refresh token when Carpathian lists where, as a best effort,
    /// then deletes it and drops everything the sign-in held.
    ///
    /// # Errors
    ///
    /// Fails when the keychain can't be read or the entry can't be deleted.
    pub async fn sign_out(&self) -> Result<(), CarpathianError> {
        self.forget();
        self.login.sign_out().await
    }

    /// Whether a sign-in is kept on this machine. It reads the keychain, never the network.
    ///
    /// # Errors
    ///
    /// Fails when the keychain can't be read.
    pub async fn signed_in(&self) -> Result<bool, CarpathianError> {
        Ok(self.login.stored().await?.is_some())
    }

    /// Who's signed in. With a kept sign-in and no fresh account in memory, it asks
    /// Carpathian, and answers with what it holds when Carpathian can't be reached.
    ///
    /// # Errors
    ///
    /// Fails when the keychain can't be read.
    pub async fn status(&self) -> Result<AccountResult, CarpathianError> {
        let signed_out = AccountResult { signed_in: false, account: None };
        if !self.signed_in().await? {
            return Ok(signed_out);
        }
        if !self.entitlements_fresh() {
            let mut session = self.login.session().await;
            match self.fetch(&mut session).await {
                Ok(_) => {}
                Err(CarpathianError::SignedOut) => return Ok(signed_out),
                Err(error) => tracing::warn!(%error, "Carpathian couldn't say who's signed in"),
            }
        }
        let known = lock(&self.known);
        let account = known.entitlements.as_ref().map(|held| held.account.clone());
        Ok(AccountResult { signed_in: true, account })
    }

    /// Every level with the person's status in it. Fetches what's older than the maximum
    /// age, and answers from memory, marked stale, when Carpathian can't be reached.
    ///
    /// # Errors
    ///
    /// Fails when the keychain can't be read.
    pub async fn access(&self) -> Result<AccessResult, CarpathianError> {
        let mut signed_in = self.signed_in().await?;
        let mut stale = false;
        if signed_in && !self.entitlements_fresh() {
            let mut session = self.login.session().await;
            match self.fetch(&mut session).await {
                Ok(_) => {}
                Err(CarpathianError::SignedOut) => signed_in = false,
                Err(error) => stale = unreached(&error),
            }
        }
        if !signed_in && !fresh(lock(&self.known).levels_fetched, Instant::now()) {
            match self.login.carpathian().levels().await {
                Ok(ladder) => self.know_levels(ladder),
                Err(error) => stale = unreached(&error),
            }
        }
        let known = lock(&self.known);
        let levels = known.ladder.infos(decisions(&known), Timestamp::now());
        Ok(AccessResult { signed_in, stale, levels })
    }

    /// Sends `application`, already checked, and returns the level with its new status.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::SignedOut`] without a sign-in, or with Carpathian's
    /// refusal, or when it can't be reached.
    pub async fn apply(&self, application: &ApplyParams) -> Result<LevelInfo, CarpathianError> {
        let mut session = self.login.session().await;
        let carpathian = self.login.carpathian();
        let sent = self.authorized(&mut session, |token| {
            let (carpathian, application) = (carpathian.clone(), application.clone());
            async move { carpathian.apply(&token, &application).await }
        });
        let decision = sent.await?;
        let mut known = lock(&self.known);
        if let Some(held) = known.entitlements.as_mut() {
            held.levels.retain(|kept| kept.level != decision.level);
            held.levels.push(decision.clone());
        }
        let infos = known.ladder.infos(decisions(&known), Timestamp::now());
        let info = infos.into_iter().find(|info| info.id == decision.level);
        info.ok_or_else(|| CarpathianError::Unexpected("it answered for another level".to_owned()))
    }

    /// The level `id` names, from the ladder in memory.
    #[must_use]
    pub fn level(&self, id: &str) -> Option<crate::access::Level> {
        lock(&self.known).ladder.find(id).cloned()
    }

    /// Whether the person may see and use a playbook, skill or tool in `category`, sent by
    /// Carpathian for the level `level` names or saved on this computer when `level` is `None`.
    /// It answers from what the daemon holds, never fetching. Something that needs a level
    /// beyond the open ones is admitted only while Carpathian confirmed it within
    /// [`ENTITLEMENT_MAX_AGE`](crate::access::ENTITLEMENT_MAX_AGE), so it's hidden while
    /// Carpathian can't be reached.
    #[must_use]
    pub fn admitted(&self, category: &str, level: Option<&str>) -> bool {
        let known = lock(&self.known);
        match needs(&known.ladder, category, level) {
            Needs::Nothing => true,
            Needs::Unknown => false,
            Needs::Levels(levels) => {
                let now = Timestamp::now();
                let held = |level: &&Level| known.ladder.grants(decisions(&known), level, now);
                fresh(known.fetched, Instant::now()) && levels.iter().all(held)
            }
        }
    }

    /// Like [`Account::admitted`], but asks Carpathian first when something gated is judged
    /// on entitlements older than the maximum age. Something open never waits on Carpathian.
    ///
    /// # Errors
    ///
    /// Fails with what made the entitlements impossible to refresh, other than a sign-out, so
    /// the caller refuses rather than trust an answer Carpathian couldn't confirm.
    pub async fn admit(
        &self,
        category: &str,
        level: Option<&str>,
    ) -> Result<bool, CarpathianError> {
        let gated = {
            let known = lock(&self.known);
            matches!(needs(&known.ladder, category, level), Needs::Levels(_))
        };
        if gated && !self.entitlements_fresh() {
            let mut session = self.login.session().await;
            if !self.entitlements_fresh() {
                match self.fetch(&mut session).await {
                    Ok(_) | Err(CarpathianError::SignedOut) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(self.admitted(category, level))
    }

    /// The playbooks and skills Carpathian sends for the levels the person holds, or `None`
    /// when nothing changed since the revision [`Account::kept`] last noted.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::SignedOut`] without a sign-in, or when Carpathian can't
    /// be reached or sends something else.
    pub async fn content(&self) -> Result<Option<Content>, CarpathianError> {
        let revision = lock(&self.known).revision.clone();
        let mut session = self.login.session().await;
        let carpathian = self.login.carpathian();
        let content = self.authorized(&mut session, |token| {
            let (carpathian, revision) = (carpathian.clone(), revision.clone());
            async move { carpathian.content(&token, revision.as_deref()).await }
        });
        content.await
    }

    /// Notes that the content at `revision` is kept, so the next fetch sends it back.
    pub fn kept(&self, revision: String) {
        lock(&self.known).revision = Some(revision);
    }

    /// Fetches the levels and entitlements and keeps both. Reads the access token first, so a
    /// signed-out daemon fails without touching the network.
    async fn fetch(&self, session: &mut Session) -> Result<Entitlements, CarpathianError> {
        let carpathian = self.login.carpathian();
        let entitlements = self.authorized(session, |token| {
            let carpathian = carpathian.clone();
            async move { carpathian.entitlements(&token).await }
        });
        let entitlements = entitlements.await?;
        self.know_levels(self.login.carpathian().levels().await?);
        let mut known = lock(&self.known);
        known.entitlements = Some(entitlements.clone());
        known.fetched = Some(Instant::now());
        Ok(entitlements)
    }

    /// Runs `call` through [`Login::authorized`], dropping the account and entitlements held
    /// in memory when the sign-in turns out to have ended.
    async fn authorized<T, F, R>(
        &self,
        session: &mut Session,
        call: F,
    ) -> Result<T, CarpathianError>
    where
        F: Fn(Secret) -> R,
        R: std::future::Future<Output = Result<T, CarpathianError>>,
    {
        let answer = self.login.authorized(session, call).await;
        if matches!(answer, Err(CarpathianError::SignedOut)) {
            self.forget();
        }
        answer
    }

    /// Drops the account and entitlements held in memory.
    fn forget(&self) {
        let mut known = lock(&self.known);
        known.entitlements = None;
        known.fetched = None;
        known.revision = None;
    }

    /// Keeps `ladder` as the levels Carpathian offers now.
    fn know_levels(&self, ladder: Ladder) {
        let mut known = lock(&self.known);
        known.ladder = ladder;
        known.levels_fetched = Some(Instant::now());
    }

    /// Whether the entitlements held are younger than the maximum age.
    fn entitlements_fresh(&self) -> bool {
        fresh(lock(&self.known).fetched, Instant::now())
    }
}

/// The decisions in `known`, or none before the first fetch.
fn decisions(known: &Known) -> &[Decision] {
    known.entitlements.as_ref().map_or(&[], |held| &held.levels)
}

/// What using something needs from the ladder.
enum Needs<'a> {
    /// Nothing beyond the open levels.
    Nothing,
    /// A level the ladder doesn't list, which no one holds, so it's never admitted.
    Unknown,
    /// Every one of these levels, none of them open.
    Levels(Vec<&'a Level>),
}

/// What something in `category`, sent by Carpathian for the level `level` names, needs from
/// `ladder`: the level gating its category, and the level it was sent for.
fn needs<'a>(ladder: &'a Ladder, category: &str, level: Option<&str>) -> Needs<'a> {
    let mut levels: Vec<&Level> = ladder.gate(category).into_iter().collect();
    if let Some(id) = level {
        match ladder.find(id) {
            Some(sent_for) if !sent_for.open => levels.push(sent_for),
            Some(_) => {}
            None => return Needs::Unknown,
        }
    }
    if levels.is_empty() { Needs::Nothing } else { Needs::Levels(levels) }
}

/// Logs that Carpathian couldn't be reached for `error`, and says the answer is stale.
fn unreached(error: &CarpathianError) -> bool {
    tracing::warn!(%error, "Synevyr answered from the access levels it already held");
    true
}
