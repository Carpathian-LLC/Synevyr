//! The fake's Synevyr API: a person's entitlements, and the applications they send, checked
//! as the contract says Carpathian checks them. `content` serves what their levels include.

use serde_json::{Value, json};

use super::{Answer, CarpathianVisit, State};

/// The most characters an organization or a role holds.
const MAX_NAME_CHARS: usize = 200;
/// The most characters an intended use or a scope holds.
const MAX_TEXT_CHARS: usize = 4_000;

/// `GET /entitlements`: the account and its latest application for each level.
pub(super) fn entitlements(state: &State, visit: &CarpathianVisit) -> Answer {
    if !bearer(state, visit) {
        return unauthorized();
    }
    let levels: Vec<&Value> = state.decisions.values().collect();
    Answer::json(200, &json!({ "account": state.settings.account, "levels": levels }))
}

/// `POST /applications`: an application for one level, left pending.
pub(super) fn applications(state: &mut State, visit: &CarpathianVisit) -> Answer {
    if !bearer(state, visit) {
        return unauthorized();
    }
    let body: Value = serde_json::from_str(&visit.body).unwrap_or_default();
    let level = body.get("level").and_then(Value::as_str).unwrap_or_default().to_owned();
    if let Some(refusal) = refused(state, &level, &body) {
        return refusal;
    }
    state.applications.push(body);
    let pending = json!({ "level": level, "status": "pending" });
    state.decisions.insert(level, pending.clone());
    Answer::json(201, &pending)
}

/// Why Carpathian refuses an application for `level` with `body`, if it does.
fn refused(state: &State, level: &str, body: &Value) -> Option<Answer> {
    let levels = state.settings.levels.get("levels").and_then(Value::as_array);
    let found = levels.into_iter().flatten().find(|each| each.get("id") == Some(&json!(level)));
    let Some(found) = found else {
        return Some(Answer::error(404, "level_not_found", "No level has that id."));
    };
    if found.get("open") == Some(&json!(true)) {
        return Some(Answer::error(
            400,
            "level_open",
            "That level is open and needs no application.",
        ));
    }
    let limits = [
        ("organization", MAX_NAME_CHARS),
        ("role", MAX_NAME_CHARS),
        ("intended_use", MAX_TEXT_CHARS),
        ("scope", MAX_TEXT_CHARS),
    ];
    for (field, most) in limits {
        let text = body.get(field).and_then(Value::as_str).unwrap_or_default().trim();
        if text.is_empty() || text.chars().count() > most {
            return Some(invalid(field, "That field is missing, blank or too long."));
        }
    }
    for field in ["authorized_only", "accepts_policy"] {
        if body.get(field) != Some(&json!(true)) {
            return Some(invalid(field, "That confirmation must be true."));
        }
    }
    let status = state.decisions.get(level).and_then(|decision| decision.get("status"));
    let open = [json!("pending"), json!("approved")];
    status.filter(|status| open.contains(status)).map(|_| {
        let already = "An application for that level is pending, or you already hold it.";
        Answer::error(409, "already_requested", already)
    })
}

/// A 400 `invalid_request` naming `field`.
fn invalid(field: &str, description: &str) -> Answer {
    let body =
        json!({ "error": "invalid_request", "error_description": description, "field": field });
    Answer::json(400, &body)
}

/// Whether `visit` carries an access token the fake issued and hasn't revoked.
pub(super) fn bearer(state: &State, visit: &CarpathianVisit) -> bool {
    let token = visit.headers.get("authorization").and_then(|value| value.strip_prefix("Bearer "));
    token.is_some_and(|token| state.access.contains(token))
}

/// A 401 as RFC 6750 writes one.
pub(super) fn unauthorized() -> Answer {
    let mut answer = Answer::error(401, "invalid_token", "The access token is expired or revoked.");
    let challenge = ("www-authenticate".to_owned(), "Bearer error=\"invalid_token\"".to_owned());
    answer.headers.push(challenge);
    answer
}
