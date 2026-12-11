//! The fake's authorization server: discovery, the authorization request a browser would
//! open, the token endpoint with PKCE and refresh token rotation, and revocation.

use std::collections::HashMap;
use std::io;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;
use url::form_urlencoded;

use super::{Answer, State};

/// Synevyr's registered client id.
const CLIENT_ID: &str = "synevyr";
/// The redirect URI every sign-in uses, with any port (RFC 8252 section 7.3).
const REDIRECT_PREFIX: &str = "http://127.0.0.1:";
/// The redirect URI's path.
const REDIRECT_PATH: &str = "/callback";

/// What the fake keeps from an authorization request it approves or declines.
pub(super) struct Authorization {
    pub(super) redirect_uri: String,
    pub(super) state: String,
    pub(super) challenge: String,
    pub(super) scope: String,
}

/// Remote connect's scope.
pub(super) const CONNECT_SCOPE: &str = "synevyr.connect";
/// The scopes Synevyr asks for: access, and remote connect.
const SCOPES: [&str; 2] = ["synevyr", CONNECT_SCOPE];

/// The authorization request in `url`, when it's the one the contract describes.
pub(super) fn authorization(issuer: &str, url: &str) -> io::Result<Authorization> {
    let url = Url::parse(url).map_err(io::Error::other)?;
    if !url.as_str().starts_with(&format!("{issuer}/oauth/authorize?")) {
        return Err(io::Error::other(format!("{url} isn't the authorization endpoint")));
    }
    let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
    let resource = format!("{issuer}/synevyr");
    let expected = [
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("code_challenge_method", "S256"),
        ("resource", resource.as_str()),
        ("service", "synevyr"),
    ];
    for (name, value) in expected {
        if query.get(name).map(String::as_str) != Some(value) {
            return Err(io::Error::other(format!("the authorization URL's {name} isn't {value}")));
        }
    }
    let field = |name: &str| query.get(name).filter(|value| !value.is_empty()).cloned();
    let Some(scope) = field("scope").filter(|scope| SCOPES.contains(&scope.as_str())) else {
        return Err(io::Error::other("the authorization URL's scope isn't one Synevyr has"));
    };
    let redirect_uri = field("redirect_uri").filter(|uri| redirects_here(uri));
    let (Some(redirect_uri), Some(state), Some(challenge)) =
        (redirect_uri, field("state"), field("code_challenge"))
    else {
        return Err(io::Error::other(
            "the authorization URL lacks a loopback redirect, state or challenge",
        ));
    };
    Ok(Authorization { redirect_uri, state, challenge, scope })
}

/// Whether `uri` is `http://127.0.0.1:{port}/callback` and nothing more.
fn redirects_here(uri: &str) -> bool {
    uri.strip_prefix(REDIRECT_PREFIX)
        .and_then(|rest| rest.strip_suffix(REDIRECT_PATH))
        .is_some_and(|port| port.parse::<u16>().is_ok())
}

/// The discovery document (RFC 8414).
pub(super) fn discovery(issuer: &str, state: &State) -> Answer {
    let settings = &state.settings;
    let named = settings.issuer_named.as_deref().unwrap_or(issuer);
    let mut document = json!({
        "issuer": named,
        "authorization_endpoint": format!("{issuer}/oauth/authorize"),
        "token_endpoint": format!("{issuer}/oauth/token"),
        "code_challenge_methods_supported": ["S256"],
        "authorization_response_iss_parameter_supported": settings.iss_parameter,
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": SCOPES,
    });
    if settings.revocation
        && let Some(fields) = document.as_object_mut()
    {
        fields.insert("revocation_endpoint".into(), json!(format!("{issuer}/oauth/revoke")));
    }
    Answer::json(200, &document)
}

/// `POST /oauth/token`, for a code or a refresh token.
pub(super) fn token(issuer: &str, state: &mut State, body: &str) -> Answer {
    let form = form(body);
    let field = |name: &str| form.get(name).map(String::as_str).unwrap_or_default();
    if field("client_id") != CLIENT_ID {
        return Answer::error(400, "invalid_request", "The client id isn't synevyr.");
    }
    if field("resource") != format!("{issuer}/synevyr") {
        return Answer::error(400, "invalid_target", "The resource isn't Synevyr's.");
    }
    let granted = match field("grant_type") {
        "authorization_code" => {
            exchange(state, field("code"), field("redirect_uri"), field("code_verifier"))
        }
        "refresh_token" => rotate(state, field("refresh_token")),
        _ => {
            return Answer::error(400, "unsupported_grant_type", "The grant type isn't supported.");
        }
    };
    match granted {
        Some(tokens) => Answer::json(200, &tokens),
        None => Answer::error(400, "invalid_grant", "The grant is spent, expired or wrong."),
    }
}

/// Tokens for `code`, when it's unspent and the redirect URI and verifier match its request.
fn exchange(state: &mut State, code: &str, redirect_uri: &str, verifier: &str) -> Option<Value> {
    let grant = state.codes.remove(code)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (grant.redirect_uri == redirect_uri && grant.challenge == challenge)
        .then(|| tokens(state, &grant.scope))
}

/// New tokens for `refresh`, which is spent. A spent one presented again ends the whole
/// sign-in, as Carpathian's reuse detection does.
fn rotate(state: &mut State, refresh: &str) -> Option<Value> {
    if state.spent.contains(refresh) {
        state.refresh.clear();
        state.access.clear();
        return None;
    }
    state.refresh.remove(refresh).then(|| {
        state.spent.insert(refresh.to_owned());
        let scope = state.scopes.get(refresh).cloned().unwrap_or_default();
        tokens(state, &scope)
    })
}

/// A fresh access and refresh token for `scope`. Remote connect's carry the organization
/// the person picked.
fn tokens(state: &mut State, scope: &str) -> Value {
    let access = state.mint("access");
    let refresh = state.mint("refresh");
    state.access.insert(access.clone());
    state.refresh.insert(refresh.clone());
    state.scopes.insert(access.clone(), scope.to_owned());
    state.scopes.insert(refresh.clone(), scope.to_owned());
    let mut tokens = json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": state.settings.expires_in.as_secs(),
        "refresh_token": refresh,
        "scope": scope,
    });
    if scope == CONNECT_SCOPE
        && let Some(fields) = tokens.as_object_mut()
    {
        fields.insert("organization".to_owned(), state.settings.organization.clone());
    }
    tokens
}

/// `POST /oauth/revoke` (RFC 7009). Revoking a refresh token ends its access tokens too.
pub(super) fn revoke(state: &mut State, body: &str) -> Answer {
    let form = form(body);
    if form.get("client_id").map(String::as_str) != Some(CLIENT_ID) {
        return Answer::error(400, "invalid_request", "The client id isn't synevyr.");
    }
    let token = form.get("token").cloned().unwrap_or_default();
    if state.refresh.remove(&token) {
        state.access.clear();
    }
    state.revoked.push(token);
    Answer { status: 200, headers: Vec::new(), body: String::new() }
}

/// The fields of a form-encoded request `body`.
fn form(body: &str) -> HashMap<String, String> {
    form_urlencoded::parse(body.as_bytes()).into_owned().collect()
}
