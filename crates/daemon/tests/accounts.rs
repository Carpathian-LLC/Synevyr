//! Conformance: `account.status`, `account.sign_in` with its `account.progress` URL, and
//! `account.sign_out`, against a fake Carpathian. The refresh token lives only in the
//! keychain, and no reply or error ever holds a code or token.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use synevyr_client::{Client, ClientError};
use synevyr_daemon::SecretStore;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::AccountInfo;
use synevyr_testkit::{FakeCarpathian, TestDaemon, carpathian_daemon, code, refusal_with_message};
use tokio::sync::{mpsc, oneshot};

/// The keychain entry the refresh token lives in, which a person may find and delete.
const KEYCHAIN_ENTRY: &str = "carpathian/refresh";

/// The refresh token the daemon's keychain holds.
fn kept(daemon: &TestDaemon) -> Option<String> {
    let secret = daemon.secrets().get(KEYCHAIN_ENTRY).unwrap();
    secret.map(|secret| secret.expose().to_owned())
}

/// The last refresh token the fake issued.
fn last_refresh(fake: &FakeCarpathian) -> String {
    fake.issued().into_iter().rev().find(|token| token.contains("refresh")).unwrap()
}

/// How many requests reached the fake at `path`.
fn visits_to(fake: &FakeCarpathian, path: &str) -> usize {
    fake.visits().iter().filter(|visit| visit.path == path).count()
}

/// Signs in, playing a browser where the person declines.
async fn declined(client: &mut Client, fake: &FakeCarpathian) -> Result<AccountInfo, ClientError> {
    let (shown, mut opened) = mpsc::unbounded_channel();
    let signing = client.sign_in(move |url| drop(shown.send(url)), pending());
    let browser = async {
        let url = opened.recv().await.unwrap();
        fake.decline(&url).await.unwrap();
    };
    tokio::join!(signing, browser).0
}

#[tokio::test]
async fn account_sign_in_approved_keeps_the_refresh_token_and_names_the_account() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    let account = fake.sign_in(&mut client).await.unwrap();
    assert_eq!(
        (account.name.as_str(), account.email.as_str()),
        ("Ada Lovelace", "ada@example.com")
    );
    assert_eq!(kept(&daemon), Some(last_refresh(&fake)));
    let status = client.account_status().await.unwrap();
    assert!(status.signed_in);
    assert_eq!(status.account, Some(account.clone()));
    fake.assert_no_token(&(account, status));
}

#[tokio::test]
async fn account_sign_in_declined_fails_with_sign_in_failed_and_keeps_nothing() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    let result = declined(&mut client, &fake).await;
    fake.assert_no_token(&result);
    let (code, _, message) = refusal_with_message(result);
    assert_eq!(code, ErrorCode::SIGN_IN_FAILED);
    assert!(message.contains("access_denied"), "{message}");
    assert_eq!(kept(&daemon), None);
    assert_eq!(visits_to(&fake, "/oauth/token"), 0);
}

#[tokio::test]
async fn account_sign_in_cancelled_after_the_url_shows_stops_listening_for_the_redirect() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    let (cancel, cancelled) = oneshot::channel::<()>();
    let mut cancel = Some(cancel);
    let mut shown = Vec::new();
    let on_url = |url: String| {
        shown.push(url);
        if let Some(cancel) = cancel.take() {
            // The receiver lives until the sign-in ends, so the send can't fail here.
            let _ = cancel.send(());
        }
    };
    let result = client.sign_in(on_url, async { drop(cancelled.await) }).await;
    assert_eq!(code(result), ErrorCode::CANCELLED);
    assert!(fake.approve(&shown[0]).await.is_err(), "the redirect still listened");
    assert_eq!(kept(&daemon), None);
    assert!(!client.account_status().await.unwrap().signed_in);
}

#[tokio::test]
async fn account_sign_in_with_carpathian_offline_fails_with_carpathian_unreachable() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.configure(|settings| settings.offline = true);
    assert_eq!(code(fake.sign_in(&mut client).await), ErrorCode::CARPATHIAN_UNREACHABLE);
    assert_eq!(kept(&daemon), None);
}

#[tokio::test]
async fn account_sign_in_where_discovery_names_another_issuer_fails_before_the_browser_opens() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.configure(|settings| settings.issuer_named = Some("https://elsewhere.example".into()));
    assert_eq!(code(fake.sign_in(&mut client).await), ErrorCode::CARPATHIAN_UNREACHABLE);
    assert_eq!(kept(&daemon), None);
}

#[tokio::test]
async fn account_status_signed_out_says_so_without_asking_carpathian() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    let status = client.account_status().await.unwrap();
    assert!(!status.signed_in);
    assert_eq!(status.account, None);
    assert!(fake.visits().is_empty(), "{:?}", fake.visits());
}

#[tokio::test]
async fn account_status_after_a_restart_refreshes_from_the_keychain_and_names_the_account() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let status = daemon.client().await.unwrap().account_status().await.unwrap();
    assert_eq!(status.account.unwrap().email, "ada@example.com");
    let refreshes =
        fake.visits().iter().filter(|visit| visit.body.contains("refresh_token=")).count();
    assert_eq!(refreshes, 1);
    assert_eq!(kept(&daemon), Some(last_refresh(&fake)));
}

#[tokio::test]
async fn account_status_with_a_sign_in_carpathian_ended_signs_out_and_empties_the_keychain() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    drop(client);
    fake.end_sign_ins();
    let daemon = daemon.restart().await.unwrap();
    let status = daemon.client().await.unwrap().account_status().await.unwrap();
    assert!(!status.signed_in);
    assert_eq!(kept(&daemon), None);
}

#[tokio::test]
async fn account_sign_out_revokes_the_refresh_token_and_empties_the_keychain() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    let refresh = last_refresh(&fake);
    client.sign_out().await.unwrap();
    assert_eq!(fake.revoked(), [refresh]);
    assert_eq!(kept(&daemon), None);
    assert!(!client.account_status().await.unwrap().signed_in);
}

#[tokio::test]
async fn account_sign_out_where_carpathian_lists_no_revocation_signs_out_without_revoking() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.configure(|settings| settings.revocation = false);
    fake.sign_in(&mut client).await.unwrap();
    client.sign_out().await.unwrap();
    assert_eq!(visits_to(&fake, "/oauth/revoke"), 0);
    assert_eq!(kept(&daemon), None);
}

#[tokio::test]
async fn account_sign_out_with_carpathian_offline_still_signs_out() {
    let (daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    fake.configure(|settings| settings.offline = true);
    client.sign_out().await.unwrap();
    assert_eq!(kept(&daemon), None);
    assert!(!client.account_status().await.unwrap().signed_in);
}

#[tokio::test]
async fn account_sign_out_signed_out_succeeds_without_asking_carpathian() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    client.sign_out().await.unwrap();
    assert!(fake.visits().is_empty(), "{:?}", fake.visits());
}
