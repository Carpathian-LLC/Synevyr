use std::sync::Arc;
use std::time::Duration;

use synevyr_protocol::methods::{ApplyParams, LevelStatus};
use synevyr_testkit::FakeCarpathian;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use super::{Account, REFRESH};
use crate::carpathian::CarpathianError;
use crate::carpathian::tests::client_of;
use crate::daemon_log::capture::Capture;
use crate::secrets::{MemoryStore, Secret, SecretStore};

/// An account signed in at `fake`, with its keychain, after the person allows the sign-in.
/// The access level tests share it.
pub(crate) async fn signed_in_at(fake: &FakeCarpathian) -> (Account, Arc<MemoryStore>) {
    let secrets = Arc::new(MemoryStore::default());
    let account = Account::new(client_of(fake), Arc::<MemoryStore>::clone(&secrets));
    let (shown, opened) = oneshot::channel();
    let show = move |url: String| drop(shown.send(url));
    let cancel = CancellationToken::new();
    let browser = async { fake.approve(&opened.await.unwrap()).await.unwrap() };
    let (signed, redirected) = tokio::join!(account.sign_in(show, &cancel), browser);
    signed.unwrap();
    assert_eq!(redirected, 200, "the redirect page didn't load");
    (account, secrets)
}

/// A complete application for `level`.
pub(crate) fn application(level: &str) -> ApplyParams {
    ApplyParams {
        level: level.to_owned(),
        organization: "Example Security LLC".to_owned(),
        role: "Penetration tester".to_owned(),
        intended_use: "Quarterly external assessments.".to_owned(),
        scope: "Hosts in each signed engagement letter.".to_owned(),
        authorized_only: true,
        accepts_policy: true,
    }
}

/// The refresh token the keychain holds.
fn kept(secrets: &MemoryStore) -> Option<String> {
    secrets.get(REFRESH).unwrap().map(|secret| secret.expose().to_owned())
}

/// The last token the fake issued whose name holds `kind`.
fn last_issued(fake: &FakeCarpathian, kind: &str) -> String {
    fake.issued().into_iter().rev().find(|token| token.contains(kind)).unwrap()
}

/// How many requests to the fake had `needle` in their body.
fn sent(fake: &FakeCarpathian, needle: &str) -> usize {
    fake.visits().iter().filter(|visit| visit.body.contains(needle)).count()
}

#[tokio::test]
async fn sign_in_keeps_the_refresh_token_in_the_keychain_and_reads_the_account() {
    let fake = FakeCarpathian::start().await.unwrap();
    let (account, secrets) = signed_in_at(&fake).await;
    assert_eq!(kept(&secrets), Some(last_issued(&fake, "refresh")));
    let status = account.status().await.unwrap();
    assert!(status.signed_in);
    assert_eq!(status.account.unwrap().email, "ada@example.com");
}

#[tokio::test]
async fn access_token_inside_the_margin_is_refreshed_and_the_rotated_token_kept() {
    let fake = FakeCarpathian::start().await.unwrap();
    fake.configure(|settings| settings.expires_in = Duration::ZERO);
    let (account, secrets) = signed_in_at(&fake).await;
    let before = sent(&fake, "grant_type=refresh_token");
    account.apply(&application("red-team")).await.unwrap();
    assert_eq!(sent(&fake, "grant_type=refresh_token"), before + 1);
    assert_eq!(kept(&secrets), Some(last_issued(&fake, "refresh")));
}

#[tokio::test]
async fn access_token_refused_with_a_401_is_refreshed_once_and_the_call_retried() {
    let fake = FakeCarpathian::start().await.unwrap();
    let (account, _secrets) = signed_in_at(&fake).await;
    fake.expire_access_tokens();
    let level = account.apply(&application("red-team")).await.unwrap();
    assert_eq!(level.status, LevelStatus::Pending);
    let posted = fake.visits().iter().filter(|visit| visit.path.ends_with("/applications")).count();
    assert_eq!(posted, 2, "the application wasn't sent again after the 401");
    assert_eq!(sent(&fake, "grant_type=refresh_token"), 1);
}

#[tokio::test]
async fn sign_in_refreshes_retries_and_a_failed_revocation_log_no_token() {
    let log = Capture::start().unwrap();
    let fake = FakeCarpathian::start().await.unwrap();
    fake.configure(|settings| settings.expires_in = Duration::ZERO);
    let (account, secrets) = signed_in_at(&fake).await;
    account.apply(&application("red-team")).await.unwrap();
    fake.configure(|settings| settings.offline = true);
    account.sign_out().await.unwrap();
    assert_eq!(kept(&secrets), None);
    let text = log.text();
    assert!(text.contains("WARN"), "the failed revocation wasn't logged: {text}");
    for token in fake.issued() {
        assert!(!text.contains(&token), "{token} reached the log: {text}");
    }
}

#[tokio::test]
async fn refresh_token_spent_twice_ends_the_sign_in_and_empties_the_keychain() {
    let fake = FakeCarpathian::start().await.unwrap();
    fake.configure(|settings| settings.expires_in = Duration::ZERO);
    let (account, secrets) = signed_in_at(&fake).await;
    let spent = fake.issued().into_iter().find(|token| token.contains("refresh")).unwrap();
    secrets.set(REFRESH, &Secret::new(spent)).unwrap();
    let error = account.apply(&application("red-team")).await.unwrap_err();
    assert!(matches!(error, CarpathianError::SignedOut), "{error}");
    assert_eq!(kept(&secrets), None);
    assert!(!account.status().await.unwrap().signed_in);
}
