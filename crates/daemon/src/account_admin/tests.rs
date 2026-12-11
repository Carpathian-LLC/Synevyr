use std::sync::Arc;

use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::ApplyParams;
use synevyr_testkit::FakeCarpathian;

use super::{checked, failed, require};
use crate::account::tests::{application, signed_in_at};
use crate::account::{Account, REFRESH};
use crate::carpathian::{Carpathian, CarpathianError, Issuer};
use crate::fixtures::NOWHERE;
use crate::providers::http_client;
use crate::secrets::{MemoryStore, Secret, SecretStore};

/// An account whose Carpathian can't be reached, with `secrets` as its keychain.
fn unreachable_with(secrets: Arc<MemoryStore>) -> Account {
    let carpathian = Carpathian::new(http_client().unwrap(), Issuer::on_this_machine(NOWHERE));
    Account::new(carpathian, secrets)
}

/// An account that was never signed in and can't reach Carpathian.
fn signed_out() -> Account {
    unreachable_with(Arc::new(MemoryStore::default()))
}

/// The pointer and message `params` is refused with.
fn refusal(params: &ApplyParams) -> (ErrorCode, Option<String>, String) {
    let error = checked(&signed_out(), params).unwrap_err();
    (error.code, error.field().map(str::to_owned), error.message)
}

#[test]
fn checked_application_for_no_level_is_level_not_found() {
    let (code, field, _) = refusal(&application("blue-team"));
    assert_eq!((code, field.as_deref()), (ErrorCode::LEVEL_NOT_FOUND, Some("/level")));
}

#[test]
fn checked_application_for_an_open_level_is_refused_at_the_level() {
    let (code, field, message) = refusal(&application("basic"));
    assert_eq!((code, field.as_deref()), (ErrorCode::INVALID_PARAMS, Some("/level")));
    assert_eq!(message, "Basic is open to everyone and needs no application.");
}

#[test]
fn checked_application_without_both_confirmations_is_refused_at_each() {
    let unconfirmed = ApplyParams { authorized_only: false, ..application("red-team") };
    assert_eq!(refusal(&unconfirmed).1.as_deref(), Some("/authorized_only"));
    let unaccepted = ApplyParams { accepts_policy: false, ..application("red-team") };
    assert_eq!(refusal(&unaccepted).1.as_deref(), Some("/accepts_policy"));
}

#[test]
fn checked_application_with_a_blank_or_long_field_names_it() {
    let blank = ApplyParams { organization: "  ".to_owned(), ..application("red-team") };
    let (_, field, message) = refusal(&blank);
    assert_eq!(
        (field.as_deref(), message.as_str()),
        (Some("/organization"), "Enter your organization.")
    );
    let long = ApplyParams { intended_use: "a".repeat(4_001), ..application("red-team") };
    let (_, field, message) = refusal(&long);
    assert_eq!(field.as_deref(), Some("/intended_use"));
    assert_eq!(message, "Keep your intended use to 4000 characters.");
}

#[test]
fn checked_application_is_trimmed_to_what_carpathian_receives() {
    let padded = ApplyParams {
        level: " red-team ".to_owned(),
        role: "  Penetration tester\n".to_owned(),
        ..application("red-team")
    };
    let sent = checked(&signed_out(), &padded).unwrap();
    assert_eq!((sent.level.as_str(), sent.role.as_str()), ("red-team", "Penetration tester"));
}

#[tokio::test]
async fn require_signed_out_refuses_a_gated_category_without_naming_a_level() {
    let error = require(&signed_out(), " Security Testing ").await.unwrap_err();
    assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
    assert_eq!(error.data, None);
    assert_eq!(error.message, "Security Testing isn't open to this person.");
}

#[tokio::test]
async fn require_lets_an_open_or_unlisted_category_through_without_a_sign_in() {
    for category in ["Research", "", "Gardening"] {
        assert!(require(&signed_out(), category).await.is_ok(), "{category:?} was refused");
    }
}

#[tokio::test]
async fn require_signed_in_with_carpathian_unreachable_refuses_as_stale() {
    let secrets = Arc::new(MemoryStore::default());
    secrets.set(REFRESH, &Secret::new("kept-refresh".to_owned())).unwrap();
    let error = require(&unreachable_with(secrets), "Defense").await.unwrap_err();
    assert_eq!(error.code, ErrorCode::CARPATHIAN_UNREACHABLE);
    assert_eq!(error.message, super::UNREACHABLE);
}

#[test]
fn failed_with_carpathian_answering_a_server_error_says_it_isnt_answering_now() {
    let error = failed(&CarpathianError::Down(503));
    assert_eq!(error.code, ErrorCode::CARPATHIAN_UNREACHABLE);
    assert_eq!(error.message, "Carpathian isn't answering right now. Try again later.");
}

#[tokio::test]
async fn require_with_a_higher_level_approved_lets_a_lower_gated_category_through() {
    let fake = FakeCarpathian::start().await.unwrap();
    fake.approve_level("red-team");
    let (account, _secrets) = signed_in_at(&fake).await;
    assert!(require(&account, "Defense").await.is_ok());
    assert!(require(&account, "Security Testing").await.is_ok());
}
