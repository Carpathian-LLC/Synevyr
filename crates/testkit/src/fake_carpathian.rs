//! Carpathian on loopback: the authorization server Synevyr signs in with, and the Synevyr
//! API that lists levels, reads entitlements, takes applications and sends the playbooks and
//! skills on the levels a person holds, built to the contract in `architecture.md`'s "Carpathian
//! accounts and access". It checks what the daemon sends as Carpathian will, so a test fails
//! when the daemon breaks the contract.

mod api;
mod connect;
mod content;
mod oauth;
mod relay;

pub use connect::APP_ID;
pub use content::sample_content;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Debug;
use std::future::pending;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_daemon::{Issuer, PROPOSED, ProposedLevel};
use synevyr_protocol::methods::AccountInfo;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use url::Url;

use crate::http;
use crate::wait::WAIT_LIMIT;

/// How long the access tokens the fake issues last unless a test shortens them.
const TOKEN_LIFETIME: Duration = Duration::from_hours(1);

/// How a [`FakeCarpathian`] behaves, which a test changes through
/// [`FakeCarpathian::configure`].
#[derive(Debug, Clone)]
pub struct CarpathianSettings {
    /// Reads each request and closes the connection without answering, as a Carpathian that
    /// can't be reached does.
    pub offline: bool,
    /// Lists a revocation endpoint in the discovery document.
    pub revocation: bool,
    /// The issuer the discovery document names, when it isn't the fake's own.
    pub issuer_named: Option<String>,
    /// Sends `iss` on the redirect and says so in the discovery document (RFC 9207).
    pub iss_parameter: bool,
    /// How long each access token lasts.
    pub expires_in: Duration,
    /// The body of `GET /levels`.
    pub levels: Value,
    /// The account `GET /entitlements` names.
    pub account: Value,
    /// Every published playbook and skill, as `{"playbooks": [...], "skills": [...]}`, each
    /// naming its level. `GET /content` sends the ones on the levels the person holds.
    pub content: Value,
    /// The organization a remote connect sign-in picks, as `{"id", "name"}`.
    pub organization: Value,
    /// How `POST /ai-key` refuses, as a status and error code, such as
    /// `(409, "ai_not_active")`. `None` issues a key.
    pub ai_refusal: Option<(u16, String)>,
    /// The models `GET /ai/v1/models` lists.
    pub ai_models: Vec<String>,
}

impl Default for CarpathianSettings {
    fn default() -> Self {
        Self {
            offline: false,
            revocation: true,
            issuer_named: None,
            iss_parameter: true,
            expires_in: TOKEN_LIFETIME,
            levels: ladder(),
            account: json!({ "name": "Ada Lovelace", "email": "ada@example.com" }),
            content: sample_content(),
            organization: json!({ "id": "org-1", "name": "Analytical Engines" }),
            ai_refusal: None,
            ai_models: vec!["carpathian-large".to_owned()],
        }
    }
}

/// One request the fake received.
#[derive(Debug, Clone)]
pub struct CarpathianVisit {
    /// The method, such as `POST`.
    pub method: String,
    /// The path and query.
    pub path: String,
    /// Every header, names lowercased.
    pub headers: HashMap<String, String>,
    /// The body as text.
    pub body: String,
}

/// A code the fake issued, and what its exchange must match.
struct Grant {
    challenge: String,
    redirect_uri: String,
    scope: String,
}

#[derive(Default)]
struct State {
    settings: CarpathianSettings,
    codes: HashMap<String, Grant>,
    refresh: HashSet<String>,
    spent: HashSet<String>,
    access: HashSet<String>,
    issued: Vec<String>,
    revoked: Vec<String>,
    minted: u32,
    decisions: BTreeMap<String, Value>,
    applications: Vec<Value>,
    visits: Vec<CarpathianVisit>,
    scopes: HashMap<String, String>,
    app: Option<Value>,
    ai_key: Option<String>,
}

/// The fake's own address and what it holds, shared with each connection it serves.
struct Server {
    issuer: String,
    state: Mutex<State>,
    relay: relay::Relay,
}

impl Server {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An answer the fake sends: status, headers and body.
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn json(status: u16, body: &Value) -> Self {
        let headers = vec![("content-type".to_owned(), "application/json".to_owned())];
        Self { status, headers, body: body.to_string() }
    }

    /// `204 No Content`, with no body.
    const fn no_content() -> Self {
        Self { status: 204, headers: Vec::new(), body: String::new() }
    }

    fn error(status: u16, error: &str, description: &str) -> Self {
        Self::json(status, &json!({ "error": error, "error_description": description }))
    }
}

/// A running fake Carpathian. It stops when dropped.
pub struct FakeCarpathian {
    server: Arc<Server>,
    port: u16,
    task: JoinHandle<()>,
    inbox: relay::Inbox,
}

impl FakeCarpathian {
    /// Starts the fake with the default [`CarpathianSettings`]: the three-level ladder, an account named
    /// Ada Lovelace, and no applications.
    ///
    /// # Errors
    ///
    /// Fails when no loopback port can be bound.
    pub async fn start() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let issuer = Issuer::on_this_machine(port).as_str().to_owned();
        let (relay, inbox) = relay::relay();
        let server = Arc::new(Server { issuer, state: Mutex::default(), relay });
        let serving = Arc::clone(&server);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, Arc::clone(&serving)));
            }
        });
        Ok(Self { server, port, task, inbox })
    }

    /// The issuer a daemon signs in at, for [`crate::TestDaemon::start_with_carpathian`].
    #[must_use]
    pub fn issuer(&self) -> Issuer {
        Issuer::on_this_machine(self.port)
    }

    /// Changes how the fake behaves from the next request on.
    pub fn configure(&self, change: impl FnOnce(&mut CarpathianSettings)) {
        change(&mut self.server.state().settings);
    }

    /// Plays the browser when the person allows the sign-in: checks the authorization URL the
    /// daemon sent, issues a code, and sends the redirect to the daemon. Returns the status the
    /// daemon answered the redirect with.
    ///
    /// # Errors
    ///
    /// Fails when the URL breaks the contract, saying how, or the redirect can't be sent.
    pub async fn approve(&self, authorization_url: &str) -> io::Result<u16> {
        let request = oauth::authorization(&self.server.issuer, authorization_url)?;
        let code = self.server.state().issue_code(&request);
        self.redirect(&request, &[("code", code.as_str())]).await
    }

    /// Plays the browser when the person declines: sends the redirect with
    /// `error=access_denied`. Returns the status the daemon answered with.
    ///
    /// # Errors
    ///
    /// Fails when the URL breaks the contract, saying how, or the redirect can't be sent.
    pub async fn decline(&self, authorization_url: &str) -> io::Result<u16> {
        let request = oauth::authorization(&self.server.issuer, authorization_url)?;
        self.redirect(&request, &[("error", "access_denied")]).await
    }

    /// Approves the person's application for `level`, as Carpathian's staff would.
    pub fn approve_level(&self, level: &str) {
        self.decide(level, json!({ "level": level, "status": "approved" }));
    }

    /// Approves the person's application for `level` until `expires_at`, written as
    /// Carpathian writes it, such as `2027-01-01T00:00:00.000000Z`.
    pub fn approve_level_until(&self, level: &str, expires_at: &str) {
        let decision = json!({ "level": level, "status": "approved", "expires_at": expires_at });
        self.decide(level, decision);
    }

    /// Denies the person's application for `level` with `reason`.
    pub fn deny_level(&self, level: &str, reason: &str) {
        self.decide(level, json!({ "level": level, "status": "denied", "reason": reason }));
    }

    /// Records `decision` as Carpathian's latest on `level`.
    fn decide(&self, level: &str, decision: Value) {
        self.server.state().decisions.insert(level.to_owned(), decision);
    }

    /// Signs `client`'s daemon in, playing the browser when the person allows it.
    ///
    /// # Errors
    ///
    /// Fails as `account.sign_in` does.
    ///
    /// # Panics
    ///
    /// When the daemon's authorization URL breaks the contract or the redirect fails.
    pub async fn sign_in(&self, client: &mut Client) -> Result<AccountInfo, ClientError> {
        let (shown, mut opened) = mpsc::unbounded_channel();
        let signing = client.sign_in(move |url| drop(shown.send(url)), pending());
        let browser = async {
            // No URL means the sign-in ended before the browser would open.
            let Some(url) = opened.recv().await else { return };
            let redirected = self.approve(&url).await;
            assert!(matches!(redirected, Ok(200)), "the redirect failed: {redirected:?}");
        };
        tokio::join!(signing, browser).0
    }

    /// Ends every access token issued so far, as Carpathian does when one expires before the
    /// daemon's clock says so. The next authenticated request gets a 401.
    pub fn expire_access_tokens(&self) {
        self.server.state().access.clear();
    }

    /// Ends every sign-in, as Carpathian does when the person or its staff revoke them. The
    /// next refresh gets `invalid_grant`.
    pub fn end_sign_ins(&self) {
        let mut state = self.server.state();
        state.refresh.clear();
        state.access.clear();
    }

    /// Every application body received, oldest first.
    #[must_use]
    pub fn applications(&self) -> Vec<Value> {
        self.server.state().applications.clone()
    }

    /// Every request received, oldest first.
    #[must_use]
    pub fn visits(&self) -> Vec<CarpathianVisit> {
        self.server.state().visits.clone()
    }

    /// Every code, access token and refresh token issued, for a test that proves none
    /// reaches a reply or a log.
    #[must_use]
    pub fn issued(&self) -> Vec<String> {
        self.server.state().issued.clone()
    }

    /// Fails the test when `shown`, as debug text, holds a code or token this fake issued.
    ///
    /// # Panics
    ///
    /// When it holds one, naming each.
    pub fn assert_no_token(&self, shown: &impl Debug) {
        let text = format!("{shown:?}");
        let held: Vec<String> =
            self.issued().into_iter().filter(|token| text.contains(token.as_str())).collect();
        assert!(held.is_empty(), "{held:?} reached {text}");
    }

    /// Every token revoked, oldest first.
    #[must_use]
    pub fn revoked(&self) -> Vec<String> {
        self.server.state().revoked.clone()
    }

    /// Sends the redirect for `request` with `outcome`, plus its `state` and, when the fake
    /// sends one, `iss`.
    async fn redirect(
        &self,
        request: &oauth::Authorization,
        outcome: &[(&str, &str)],
    ) -> io::Result<u16> {
        let iss = self.server.state().settings.iss_parameter.then_some(self.server.issuer.as_str());
        let mut target = Url::parse(&request.redirect_uri).map_err(io::Error::other)?;
        target.query_pairs_mut().extend_pairs(outcome).append_pair("state", &request.state);
        if let Some(iss) = iss {
            target.query_pairs_mut().append_pair("iss", iss);
        }
        tokio::time::timeout(WAIT_LIMIT, visit(&target))
            .await
            .map_err(|_| io::Error::other("the daemon didn't answer the redirect"))?
    }
}

impl Drop for FakeCarpathian {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl State {
    /// A fresh token with `kind` in it, recorded as issued.
    fn mint(&mut self, kind: &str) -> String {
        self.minted = self.minted.saturating_add(1);
        let token = format!("fake-carpathian-{kind}-{:04}", self.minted);
        self.issued.push(token.clone());
        token
    }

    fn issue_code(&mut self, request: &oauth::Authorization) -> String {
        let code = self.mint("code");
        let grant = Grant {
            challenge: request.challenge.clone(),
            redirect_uri: request.redirect_uri.clone(),
            scope: request.scope.clone(),
        };
        self.codes.insert(code.clone(), grant);
        code
    }
}

/// Sends `GET target` the way a browser follows a redirect, and returns the status.
async fn visit(target: &Url) -> io::Result<u16> {
    let host = target.host_str().unwrap_or_default();
    let port = target.port().unwrap_or_default();
    let mut stream = TcpStream::connect((host, port)).await?;
    let path = &target[url::Position::BeforePath..];
    let request = format!("GET {path} HTTP/1.1\r\nhost: {host}:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    let status = answer.split_whitespace().nth(1).and_then(|status| status.parse().ok());
    status.ok_or_else(|| io::Error::other("the redirect's answer had no status"))
}

async fn serve(mut stream: TcpStream, server: Arc<Server>) {
    let Ok(Some(request)) = http::read_request(&mut stream).await else {
        return;
    };
    let visit = CarpathianVisit {
        method: request.method,
        path: request.path,
        headers: request.headers,
        body: String::from_utf8_lossy(&request.body).into_owned(),
    };
    let answer = {
        let mut state = server.state();
        state.visits.push(visit.clone());
        if state.settings.offline {
            return;
        }
        if visit.path == relay::PATH {
            None
        } else {
            Some(route(&server.issuer, &mut state, &visit))
        }
    };
    let Some(answer) = answer else {
        relay::accept(stream, server, &visit).await;
        return;
    };
    // A failed write means the daemon left, which the test sees in what it got.
    let _ = http::respond_with(&mut stream, answer.status, &answer.headers, answer.body.as_bytes())
        .await;
}

fn route(issuer: &str, state: &mut State, visit: &CarpathianVisit) -> Answer {
    let path = visit.path.split('?').next().unwrap_or_default();
    match (visit.method.as_str(), path) {
        ("GET", "/.well-known/oauth-authorization-server") => oauth::discovery(issuer, state),
        ("POST", "/oauth/token") => oauth::token(issuer, state, &visit.body),
        ("POST", "/oauth/revoke") => oauth::revoke(state, &visit.body),
        ("GET", "/synevyr/v1/levels") => Answer::json(200, &state.settings.levels),
        ("GET", "/synevyr/v1/entitlements") => api::entitlements(state, visit),
        ("POST", "/synevyr/v1/applications") => api::applications(state, visit),
        ("GET", "/synevyr/v1/content") => content::content(state, visit),
        ("POST", "/synevyr/v1/apps") => connect::register(state, visit),
        ("PATCH", "/synevyr/v1/apps/self") => connect::update(state, visit),
        ("DELETE", "/synevyr/v1/apps/self") => connect::remove(state, visit),
        ("POST", "/synevyr/v1/ai-key") => connect::ai_key(issuer, state, visit),
        ("DELETE", "/synevyr/v1/ai-key") => connect::drop_ai_key(state, visit),
        ("GET", "/ai/v1/models") => connect::models(state, visit),
        _ => Answer::error(404, "not_found", "No such endpoint."),
    }
}

/// The ladder `GET /levels` serves by default: the daemon's [`PROPOSED`] one, with
/// descriptions a test can tell from the daemon's own.
fn ladder() -> Value {
    let level = |level: &ProposedLevel| {
        json!({
            "id": level.id, "name": level.name, "rank": level.rank, "open": level.open,
            "description": format!("{}, as the fake Carpathian describes it.", level.name),
            "categories": level.categories,
        })
    };
    json!({ "levels": PROPOSED.iter().map(level).collect::<Vec<_>>() })
}
