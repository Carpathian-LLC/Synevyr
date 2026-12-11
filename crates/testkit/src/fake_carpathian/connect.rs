//! The fake's remote connect API: registering this computer, its AI key, and the AI service's
//! model list, checked as `architecture.md`'s "Carpathian remote connect" says Carpathian
//! checks them.

use std::future::pending;

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_protocol::methods::ConnectResult;
use tokio::sync::mpsc;

use super::api::{bearer, unauthorized};
use super::oauth::CONNECT_SCOPE;
use super::{Answer, CarpathianVisit, FakeCarpathian, State};

/// The id the fake gives the computer that registers.
pub const APP_ID: &str = "app-1";

/// Whether `visit` carries a remote connect access token the fake issued.
pub(super) fn connect_bearer(state: &State, visit: &CarpathianVisit) -> bool {
    let token = visit.headers.get("authorization").and_then(|value| value.strip_prefix("Bearer "));
    let scope = token.and_then(|token| state.scopes.get(token));
    bearer(state, visit) && scope.is_some_and(|scope| scope == CONNECT_SCOPE)
}

/// `POST /apps`: registers the computer, which needs a name, protocol and both keys.
pub(super) fn register(state: &mut State, visit: &CarpathianVisit) -> Answer {
    if !connect_bearer(state, visit) {
        return unauthorized();
    }
    let body: Value = serde_json::from_str(&visit.body).unwrap_or_default();
    let given = |name: &str| body.get(name).and_then(Value::as_str).is_some_and(|v| !v.is_empty());
    let fields = ["name", "protocol", "box_key", "sign_key"];
    if let Some(missing) = fields.into_iter().find(|name| !given(name)) {
        let why = "A field is missing.";
        let body =
            json!({ "error": "invalid_request", "error_description": why, "field": missing });
        return Answer::json(400, &body);
    }
    let mut app = body;
    if let Some(fields) = app.as_object_mut() {
        fields.insert("app_id".to_owned(), json!(APP_ID));
    }
    state.app = Some(app);
    Answer::json(201, &json!({ "app_id": APP_ID, "organization": state.settings.organization }))
}

/// `PATCH /apps/self`: a new name or protocol for the computer.
pub(super) fn update(state: &mut State, visit: &CarpathianVisit) -> Answer {
    if !connect_bearer(state, visit) {
        return unauthorized();
    }
    let body: Value = serde_json::from_str(&visit.body).unwrap_or_default();
    let Some(app) = state.app.as_mut().and_then(Value::as_object_mut) else {
        return Answer::error(404, "not_found", "This computer isn't registered.");
    };
    for name in ["name", "protocol"] {
        if let Some(value) = body.get(name) {
            app.insert(name.to_owned(), value.clone());
        }
    }
    Answer::json(200, &Value::Object(app.clone()))
}

/// `DELETE /apps/self`: removes the computer.
pub(super) fn remove(state: &mut State, visit: &CarpathianVisit) -> Answer {
    if !connect_bearer(state, visit) {
        return unauthorized();
    }
    state.app = None;
    Answer::no_content()
}

/// `POST /ai-key`: a new AI key replacing the last, or the refusal the test set.
pub(super) fn ai_key(issuer: &str, state: &mut State, visit: &CarpathianVisit) -> Answer {
    if !connect_bearer(state, visit) {
        return unauthorized();
    }
    if let Some((status, error)) = state.settings.ai_refusal.clone() {
        return Answer::error(status, &error, "Carpathian refused the AI key.");
    }
    let key = state.mint("ai");
    state.ai_key = Some(key.clone());
    Answer::json(200, &json!({ "api_key": key, "base_url": format!("{issuer}/ai/v1") }))
}

/// `DELETE /ai-key`: the key stops working.
pub(super) fn drop_ai_key(state: &mut State, visit: &CarpathianVisit) -> Answer {
    if !connect_bearer(state, visit) {
        return unauthorized();
    }
    state.ai_key = None;
    Answer::no_content()
}

/// `GET /ai/v1/models`, for the live AI key, in the shape OpenAI's API answers.
pub(super) fn models(state: &State, visit: &CarpathianVisit) -> Answer {
    let token = visit.headers.get("authorization").and_then(|value| value.strip_prefix("Bearer "));
    if token.is_none() || token != state.ai_key.as_deref() {
        return unauthorized();
    }
    let data: Vec<Value> =
        state.settings.ai_models.iter().map(|id| json!({ "id": id, "object": "model" })).collect();
    Answer::json(200, &json!({ "object": "list", "data": data }))
}

impl FakeCarpathian {
    /// Turns remote connect on for `client`'s daemon, playing the browser when the person
    /// allows the sign-in.
    ///
    /// # Errors
    ///
    /// Fails as `connect.turn_on` does.
    ///
    /// # Panics
    ///
    /// When the daemon's authorization URL breaks the contract or the redirect fails.
    pub async fn turn_on_connect(&self, client: &mut Client) -> Result<ConnectResult, ClientError> {
        let (shown, mut opened) = mpsc::unbounded_channel();
        let turning = client.connect_turn_on(move |url| drop(shown.send(url)), pending());
        let browser = async {
            let Some(url) = opened.recv().await else { return };
            let redirected = self.approve(&url).await;
            assert!(matches!(redirected, Ok(200)), "the redirect failed: {redirected:?}");
        };
        tokio::join!(turning, browser).0
    }

    /// The computer registered for remote connect, as `GET /apps` would show it.
    #[must_use]
    pub fn app(&self) -> Option<Value> {
        self.server.state().app.clone()
    }

    /// The AI key that works now, if one does.
    #[must_use]
    pub fn ai_key(&self) -> Option<String> {
        self.server.state().ai_key.clone()
    }
}
