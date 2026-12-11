use std::sync::Mutex;

use reqwest::Url;
use synevyr_testkit::{FakeCarpathian, FakeSite, Page};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::tokens::CodeGrant;
use super::{
    Carpathian, CarpathianError, Issuer, Metadata, Redirect, SCOPE, Tokens, challenge, random_token,
};
use crate::providers::http_client;
use crate::secrets::Secret;

/// RFC 7636 appendix B's code verifier, and the challenge it publishes for it.
const RFC_VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const RFC_CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

/// A token a test hides in an answer, to prove no error repeats it.
const HIDDEN_TOKEN: &str = "hidden-access-token-5150";

/// A discovery document for Carpathian with every endpoint on `https`.
fn metadata() -> Metadata {
    Metadata {
        issuer: super::CARPATHIAN_ISSUER.to_owned(),
        authorization_endpoint: "https://api.carpathian.ai/oauth/authorize".to_owned(),
        token_endpoint: "https://api.carpathian.ai/oauth/token".to_owned(),
        revocation_endpoint: Some("https://api.carpathian.ai/oauth/revoke".to_owned()),
        code_challenge_methods_supported: vec!["S256".to_owned()],
        authorization_response_iss_parameter_supported: true,
    }
}

/// A client of `fake`, which the account's tests share.
pub(crate) fn client_of(fake: &FakeCarpathian) -> Carpathian {
    let port = fake.issuer().as_str().rsplit(':').next().unwrap().parse().unwrap();
    Carpathian::new(http_client().unwrap(), Issuer::on_this_machine(port))
}

/// Waits on a fresh redirect for `state`, checking `iss` against `issuer` when given.
async fn waiting(
    state: &str,
    issuer: Option<&str>,
) -> (String, JoinHandle<Result<Secret, CarpathianError>>) {
    let redirect = Redirect::bind().await.unwrap();
    let uri = redirect.uri().to_owned();
    let (state, issuer) = (state.to_owned(), issuer.map(str::to_owned));
    let task = tokio::spawn(async move { redirect.code(&state, issuer.as_deref()).await });
    (uri, task)
}

/// Sends `GET target` to the host of `uri`, as a browser following a redirect does, and
/// returns the status it answered with.
async fn get(uri: &str, target: &str) -> u16 {
    let url = Url::parse(uri).unwrap();
    let address = format!("{}:{}", url.host_str().unwrap(), url.port().unwrap());
    let mut stream = TcpStream::connect(&address).await.unwrap();
    let request = format!("GET {target} HTTP/1.1\r\nhost: {address}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer.split_whitespace().nth(1).unwrap().parse().unwrap()
}

/// Whether anything still listens at the host and port of `uri`.
async fn listening(uri: &str) -> bool {
    let url = Url::parse(uri).unwrap();
    TcpStream::connect((url.host_str().unwrap(), url.port().unwrap())).await.is_ok()
}

/// What exchanging a code gets from a token endpoint that answers with `page`.
async fn exchanged(page: Page) -> Result<Tokens, CarpathianError> {
    let site = FakeSite::start(vec![("/token", page)]).await.unwrap();
    let carpathian = Carpathian::new(http_client().unwrap(), Issuer::on_this_machine(1));
    let metadata = Metadata { token_endpoint: site.url("/token"), ..metadata() };
    let (code, verifier) = (Secret::new("code".to_owned()), Secret::new(RFC_VERIFIER.to_owned()));
    let code =
        CodeGrant { code: &code, verifier: &verifier, redirect_uri: "http://127.0.0.1:9/callback" };
    carpathian.exchange(&metadata, &code).await
}

/// A JSON page with `status` and `body`.
fn json_page(status: u16, body: &str) -> Page {
    let headers = vec![("content-type".to_owned(), "application/json".to_owned())];
    Page::Complete { status, headers, body: body.as_bytes().to_vec() }
}

#[test]
fn challenge_of_the_rfc_7636_verifier_is_its_published_challenge() {
    assert_eq!(challenge(RFC_VERIFIER), RFC_CHALLENGE);
}

#[test]
fn random_token_is_43_url_safe_characters_and_never_repeats() {
    let (first, second) = (random_token().unwrap(), random_token().unwrap());
    assert_eq!(first.len(), 43);
    assert!(first.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    assert_ne!(first, second);
}

#[test]
fn checked_metadata_over_https_for_its_issuer_is_kept() {
    assert!(metadata().checked(&Issuer::carpathian()).is_ok());
}

#[test]
fn checked_metadata_naming_another_issuer_is_refused() {
    let named = Metadata { issuer: "https://api.carpathian.ai/".to_owned(), ..metadata() };
    let error = named.checked(&Issuer::carpathian()).unwrap_err();
    assert!(error.to_string().contains("names another issuer"), "{error}");
}

#[test]
fn checked_metadata_without_s256_is_refused() {
    let plain = Metadata { code_challenge_methods_supported: vec!["plain".into()], ..metadata() };
    let error = plain.checked(&Issuer::carpathian()).unwrap_err();
    assert!(error.to_string().contains("S256"), "{error}");
}

#[test]
fn checked_metadata_with_plain_http_off_this_machine_is_refused() {
    let revoke = Some("http://api.carpathian.ai/oauth/revoke".to_owned());
    let error = Metadata { revocation_endpoint: revoke, ..metadata() }
        .checked(&Issuer::carpathian())
        .unwrap_err();
    assert!(error.to_string().contains("isn't https"), "{error}");
}

#[tokio::test]
async fn redirect_on_another_path_or_state_is_ignored_until_the_matching_one() {
    let (uri, task) = waiting("s1", None).await;
    assert_eq!(get(&uri, "/favicon.ico").await, 404);
    assert_eq!(get(&uri, "/callback?code=wrong&state=s2").await, 400);
    assert_eq!(get(&uri, "/callback?code=c1&state=s1").await, 200);
    assert_eq!(task.await.unwrap().unwrap().expose(), "c1");
    assert!(!listening(&uri).await, "the redirect still listens after its one request");
}

#[tokio::test]
async fn redirect_with_an_error_ends_the_sign_in_naming_only_its_code() {
    let (uri, task) = waiting("s1", None).await;
    get(&uri, "/callback?error=access_denied%3Cb%3E&state=s1").await;
    let error = task.await.unwrap().unwrap_err();
    let expected = "The sign-in didn't finish: Carpathian ended the sign-in with access_deniedb.";
    assert_eq!(error.to_string(), expected);
}

#[tokio::test]
async fn redirect_from_another_issuer_ends_the_sign_in() {
    let (uri, task) = waiting("s1", Some(super::CARPATHIAN_ISSUER)).await;
    get(&uri, "/callback?code=c1&state=s1&iss=https%3A%2F%2Fapi.example").await;
    let error = task.await.unwrap().unwrap_err();
    assert!(error.to_string().contains("another issuer"), "{error}");
}

#[tokio::test]
async fn redirect_without_a_code_ends_the_sign_in() {
    let (uri, task) = waiting("s1", None).await;
    get(&uri, "/callback?state=s1").await;
    let error = task.await.unwrap().unwrap_err();
    assert!(error.to_string().contains("no code came"), "{error}");
}

#[tokio::test]
async fn sign_in_url_asks_for_exactly_what_the_contract_names() {
    let fake = FakeCarpathian::start().await.unwrap();
    let cancel = CancellationToken::new();
    let shown = Mutex::new(String::new());
    let show = |url: String| {
        *shown.lock().unwrap() = url;
        cancel.cancel();
    };
    client_of(&fake).sign_in(SCOPE, show, &cancel).await.unwrap_err();
    let url = Url::parse(&shown.lock().unwrap()).unwrap();
    let issuer = fake.issuer().as_str().to_owned();
    assert_eq!(url.as_str().split('?').next().unwrap(), format!("{issuer}/oauth/authorize"));
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let names: Vec<&str> = pairs.iter().map(|(name, _)| name.as_str()).collect();
    let order = ["response_type", "client_id", "redirect_uri", "scope", "state"];
    let rest = ["code_challenge", "code_challenge_method", "resource", "service"];
    assert_eq!(names, [order.as_slice(), rest.as_slice()].concat());
    let value = |at: usize| pairs[at].1.clone();
    assert_eq!([value(0), value(1), value(3), value(6)], ["code", "synevyr", "synevyr", "S256"]);
    assert_eq!((value(7), value(8)), (format!("{issuer}/synevyr"), "synevyr".to_owned()));
    assert!(value(2).starts_with("http://127.0.0.1:") && value(2).ends_with("/callback"));
    assert_eq!((value(4).len(), value(5).len()), (43, 43));
}

#[tokio::test]
async fn sign_in_cancelled_while_waiting_is_cancelled_and_closes_the_redirect() {
    let fake = FakeCarpathian::start().await.unwrap();
    let cancel = CancellationToken::new();
    let shown = Mutex::new(String::new());
    let show = |url: String| {
        *shown.lock().unwrap() = url;
        cancel.cancel();
    };
    let error = client_of(&fake).sign_in(SCOPE, show, &cancel).await.unwrap_err();
    assert!(matches!(error, CarpathianError::Cancelled), "{error}");
    let url = Url::parse(&shown.lock().unwrap()).unwrap();
    let redirect = url.query_pairs().find(|(name, _)| name == "redirect_uri").unwrap().1;
    assert!(!listening(&redirect).await, "the redirect still listens after the cancel");
}

#[tokio::test]
async fn sign_in_not_finished_within_the_limit_fails_and_closes_the_redirect() {
    let fake = FakeCarpathian::start().await.unwrap();
    let shown = Mutex::new(String::new());
    let show = |url: String| {
        // From here the clock moves only when nothing else can, so the wait runs out at once.
        tokio::time::pause();
        *shown.lock().unwrap() = url;
    };
    let error = client_of(&fake).sign_in(SCOPE, show, &CancellationToken::new()).await.unwrap_err();
    tokio::time::resume();
    assert!(error.to_string().contains("wasn't finished in time"), "{error}");
    let url = Url::parse(&shown.lock().unwrap()).unwrap();
    let redirect = url.query_pairs().find(|(name, _)| name == "redirect_uri").unwrap().1;
    assert!(!listening(&redirect).await, "the redirect still listens after the time ran out");
}

#[tokio::test]
async fn exchange_answered_with_another_token_type_is_refused() {
    let body = r#"{"access_token": "a", "token_type": "mac", "expires_in": 60}"#;
    let error = exchanged(json_page(200, body)).await.unwrap_err();
    assert!(error.to_string().contains("Bearer"), "{error}");
}

#[tokio::test]
async fn exchange_refused_keeps_carpathians_code_and_sentence() {
    let body = r#"{"error": "invalid_grant", "error_description": "The code is spent."}"#;
    let error = exchanged(json_page(400, body)).await.unwrap_err();
    assert!(error.is("invalid_grant"));
    assert_eq!(error.to_string(), "The code is spent.");
}

#[tokio::test]
async fn exchange_answered_401_or_a_server_error_is_unauthorized_or_down() {
    let unauthorized = exchanged(json_page(401, "{}")).await.unwrap_err();
    assert!(matches!(unauthorized, CarpathianError::Unauthorized), "{unauthorized}");
    let failing = exchanged(json_page(503, "{}")).await.unwrap_err();
    assert!(matches!(failing, CarpathianError::Down(503)), "{failing}");
    let said = failing.to_string();
    assert_eq!(said, "Carpathian isn't answering right now (status 503). Try again later.");
}

#[tokio::test]
async fn exchange_answer_that_doesnt_parse_never_repeats_what_it_held() {
    let body = format!(r#"{{"access_token": "{HIDDEN_TOKEN}", "token_type": "#);
    let error = exchanged(json_page(200, &body)).await.unwrap_err();
    assert!(!format!("{error} {error:?}").contains(HIDDEN_TOKEN), "{error:?}");
    assert!(error.to_string().contains("line 1"), "{error}");
}
