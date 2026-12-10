use serde_json::json;

use super::{
    ACCESS_APPLY, ACCESS_LIST, ACCOUNT_PROGRESS, ACCOUNT_SIGN_IN, ACCOUNT_SIGN_OUT, ACCOUNT_STATUS,
    AccessResult, AccountInfo, AccountResult, ApplyParams, LevelInfo, LevelStatus,
};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::{CATALOG, Direction, MethodSpec};

fn spec(name: &str) -> &'static MethodSpec {
    CATALOG.iter().find(|spec| spec.name == name).unwrap()
}

#[test]
fn catalog_lists_every_account_and_access_method() {
    for name in [ACCOUNT_STATUS, ACCOUNT_SIGN_IN, ACCOUNT_SIGN_OUT, ACCESS_LIST, ACCESS_APPLY] {
        assert_eq!(spec(name).direction, Direction::Request, "{name}");
    }
    assert_eq!(spec(ACCOUNT_PROGRESS).direction, Direction::ToClient);
}

#[test]
fn catalog_sign_in_can_be_cancelled_fail_and_find_carpathian_unreachable() {
    let errors = spec(ACCOUNT_SIGN_IN).errors;
    for code in [ErrorCode::CANCELLED, ErrorCode::SIGN_IN_FAILED, ErrorCode::CARPATHIAN_UNREACHABLE]
    {
        assert!(errors.contains(&code), "{}", code.name());
    }
}

#[test]
fn catalog_apply_lists_every_way_an_application_is_refused() {
    let errors = spec(ACCESS_APPLY).errors;
    for code in [
        ErrorCode::INVALID_PARAMS,
        ErrorCode::NOT_SIGNED_IN,
        ErrorCode::LEVEL_NOT_FOUND,
        ErrorCode::APPLICATION_REFUSED,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ] {
        assert!(errors.contains(&code), "{}", code.name());
    }
}

#[test]
fn account_result_leaves_the_account_off_the_wire_when_unknown() {
    let out = AccountResult { signed_in: false, account: None };
    assert_eq!(serde_json::to_value(&out).unwrap(), json!({"signed_in": false}));
    let account = AccountInfo { name: "Ada".into(), email: "ada@example.com".into() };
    let signed_in = AccountResult { signed_in: true, account: Some(account) };
    let value = serde_json::to_value(&signed_in).unwrap();
    assert_eq!(value["account"], json!({"name": "Ada", "email": "ada@example.com"}));
}

#[test]
fn level_status_is_written_in_snake_case() {
    let names = [
        (LevelStatus::Included, "included"),
        (LevelStatus::NotRequested, "not_requested"),
        (LevelStatus::Pending, "pending"),
        (LevelStatus::Approved, "approved"),
        (LevelStatus::Denied, "denied"),
        (LevelStatus::Ended, "ended"),
    ];
    for (status, name) in names {
        assert_eq!(serde_json::to_value(status).unwrap(), json!(name));
    }
}

#[test]
fn level_info_leaves_the_reason_off_the_wire_without_a_denial() {
    let level = LevelInfo {
        id: "defense-team".into(),
        name: "Defense Team".into(),
        description: String::new(),
        rank: 1,
        open: false,
        categories: vec!["Defense".into()],
        status: LevelStatus::Pending,
        reason: None,
    };
    let value = serde_json::to_value(&level).unwrap();
    assert!(value.get("reason").is_none());
    let back: AccessResult =
        decode(ACCESS_LIST, json!({"signed_in": true, "stale": false, "levels": [value]})).unwrap();
    assert_eq!(back.levels, vec![level]);
}

#[test]
fn apply_params_confirmations_default_to_false_when_left_out() {
    let params: ApplyParams = decode(
        ACCESS_APPLY,
        json!({"level": "red-team", "organization": "Example", "role": "Tester",
               "intended_use": "Assessments", "scope": "Our hosts"}),
    )
    .unwrap();
    assert!(!params.authorized_only);
    assert!(!params.accepts_policy);
}

#[test]
fn apply_params_carry_exactly_the_fields_carpathian_takes() {
    let params = ApplyParams {
        level: "red-team".into(),
        organization: "Example".into(),
        role: "Tester".into(),
        intended_use: "Assessments".into(),
        scope: "Our hosts".into(),
        authorized_only: true,
        accepts_policy: true,
    };
    let value = serde_json::to_value(&params).unwrap();
    let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    let sent = [
        "accepts_policy",
        "authorized_only",
        "intended_use",
        "level",
        "organization",
        "role",
        "scope",
    ];
    assert_eq!(keys, sent);
}

/// An approval that ended is told apart from a denial, so the console can offer to renew it.
#[test]
fn level_info_for_an_ended_approval_carries_when_it_ended_as_the_reason() {
    let wire = json!({"signed_in": true, "stale": false, "levels": [{
        "id": "red-team", "name": "Red Team", "description": "", "rank": 2, "open": false,
        "categories": ["Security Testing"], "status": "ended", "reason": "2026-11-30"}]});
    let back: AccessResult = decode(ACCESS_LIST, wire).unwrap();
    let level = &back.levels[0];
    assert_eq!((level.status, level.reason.as_deref()), (LevelStatus::Ended, Some("2026-11-30")));
}
