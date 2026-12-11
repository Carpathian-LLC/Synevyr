use serde_json::json;

use super::{
    CONNECT_MODELS, CONNECT_PAIR_DECIDE, CONNECT_STATUS, CONNECT_TURN_OFF, CONNECT_TURN_ON,
    CONNECT_UNPAIR, ConnectResult, PairDecideParams, REMOTE_METHODS,
};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::{CATALOG, Direction, MethodSpec, TOOL_AUTO};

fn spec(name: &str) -> &'static MethodSpec {
    CATALOG.iter().find(|spec| spec.name == name).unwrap()
}

#[test]
fn catalog_lists_every_connect_method_as_a_request_answering_connect_result() {
    let names = [
        CONNECT_STATUS,
        CONNECT_TURN_ON,
        CONNECT_TURN_OFF,
        CONNECT_PAIR_DECIDE,
        CONNECT_UNPAIR,
        CONNECT_MODELS,
    ];
    for name in names {
        assert_eq!(
            (spec(name).direction, spec(name).result),
            (Direction::Request, "ConnectResult")
        );
    }
    assert!(spec(CONNECT_TURN_ON).errors.contains(&ErrorCode::CANCELLED));
    assert!(spec(CONNECT_MODELS).errors.contains(&ErrorCode::AI_NOT_ACTIVE));
    assert!(spec(CONNECT_MODELS).errors.contains(&ErrorCode::AI_KEY_NOT_ALLOWED));
}

#[test]
fn remote_methods_are_all_in_the_catalog_and_leave_out_auto_and_changes() {
    for name in REMOTE_METHODS {
        spec(name);
    }
    for never in [TOOL_AUTO, CONNECT_TURN_OFF, "provider.add", "account.sign_out", "skill.save"] {
        assert!(!REMOTE_METHODS.contains(&never), "{never}");
    }
}

#[test]
fn connect_result_off_omits_the_organization_and_removed() {
    let off = serde_json::to_value(ConnectResult::default()).unwrap();
    let expected =
        json!({"on": false, "online": false, "models": false, "peers": [], "pairings": []});
    assert_eq!(off, expected);
}

#[test]
fn pair_decide_params_need_both_fields() {
    let decided: PairDecideParams =
        decode(CONNECT_PAIR_DECIDE, json!({"pairing_id": "p1", "accept": true})).unwrap();
    assert!(decided.accept);
    assert!(decode::<PairDecideParams>(CONNECT_PAIR_DECIDE, json!({"pairing_id": "p1"})).is_err());
}

#[test]
fn connect_error_codes_have_names() {
    let codes = [
        (ErrorCode::CONNECT_OFF, "CONNECT_OFF"),
        (ErrorCode::PAIRING_NOT_FOUND, "PAIRING_NOT_FOUND"),
        (ErrorCode::PEER_NOT_FOUND, "PEER_NOT_FOUND"),
        (ErrorCode::AI_NOT_ACTIVE, "AI_NOT_ACTIVE"),
        (ErrorCode::AI_KEY_NOT_ALLOWED, "AI_KEY_NOT_ALLOWED"),
    ];
    for (code, name) in codes {
        assert_eq!(code.name(), name);
    }
}
