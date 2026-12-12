use serde_json::json;

use super::{ErrorCode, Message, Notification, Outcome, Request, RequestId, Response, RpcError};
use super::{decode, encode};

fn round_trip(message: &impl serde::Serialize) -> Message {
    let line = encode(message).unwrap();
    assert!(line.ends_with('\n') && !line.trim_end().contains('\n'), "{line:?}");
    Message::parse(&line).unwrap()
}

#[test]
fn parse_request_round_trips() {
    let request = Request::new(RequestId::Number(7), "daemon.status", json!({}));
    assert_eq!(round_trip(&request), Message::Request(request));
}

#[test]
fn parse_notification_has_no_id() {
    let note = Notification::new("$/cancel", json!({"id": 7}));
    assert_eq!(round_trip(&note), Message::Notification(note));
}

#[test]
fn parse_success_response_round_trips() {
    let response = Response::ok(RequestId::Text("a".into()), json!({"ok": true}));
    assert_eq!(round_trip(&response), Message::Response(response));
}

#[test]
fn parse_error_response_round_trips_with_its_code_and_data() {
    let error = RpcError::new(ErrorCode::MODEL_NOT_FOUND, "no model x").with_data(json!(["y"]));
    let response = Response::err(Some(RequestId::Number(1)), error);
    assert_eq!(round_trip(&response), Message::Response(response));
}

#[test]
fn encode_response_writes_result_or_error_never_both() {
    let ok = encode(&Response::ok(RequestId::Number(1), json!(1))).unwrap();
    assert!(ok.contains("\"result\":1") && !ok.contains("error"), "{ok}");
    let err = encode(&Response::err(None, RpcError::new(ErrorCode::INTERNAL, "x"))).unwrap();
    assert!(err.contains("\"error\":") && !err.contains("result"), "{err}");
    assert!(err.contains("\"id\":null"), "{err}");
}

#[test]
fn parse_request_without_params_gets_null_params() {
    let parsed = Message::parse(r#"{"jsonrpc":"2.0","id":1,"method":"daemon.status"}"#).unwrap();
    let Message::Request(request) = parsed else { panic!("not a request: {parsed:?}") };
    assert_eq!(request.params, serde_json::Value::Null);
}

#[test]
fn parse_rejects_text_that_is_not_json() {
    assert!(Message::parse("hello").is_err());
}

#[test]
fn parse_rejects_json_without_the_version_marker() {
    assert!(Message::parse(r#"{"id":1,"method":"daemon.status"}"#).is_err());
    assert!(Message::parse(r#"{"jsonrpc":"1.0","id":1,"method":"x"}"#).is_err());
}

#[test]
fn parse_rejects_a_response_with_neither_result_nor_error() {
    assert!(Message::parse(r#"{"jsonrpc":"2.0","id":1}"#).is_err());
}

#[test]
fn decode_wrong_shape_names_the_method() {
    let error = decode::<u32>("daemon.status", json!("x")).unwrap_err().to_string();
    assert!(error.contains("daemon.status"), "{error}");
}

#[test]
fn rpc_error_invalid_field_is_invalid_params_pointing_at_the_field_in_its_data() {
    let error = RpcError::invalid_field("/steps/2/name", "Every step needs a name.");
    assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
    assert_eq!(error.data, Some(json!({"field": "/steps/2/name"})));
    assert_eq!(error.field(), Some("/steps/2/name"));
}

#[test]
fn rpc_error_with_field_keeps_its_code_and_points_at_the_field() {
    let error = RpcError::with_field(ErrorCode::KEY_REQUIRED, "/api_key", "It needs a key.");
    assert_eq!(error.code, ErrorCode::KEY_REQUIRED);
    assert_eq!(error.message, "It needs a key.");
    assert_eq!(error.field(), Some("/api_key"));
}

#[test]
fn rpc_error_field_without_a_pointer_in_its_data_is_none() {
    let error = RpcError::new(ErrorCode::MODEL_NOT_FOUND, "no model x").with_data(json!(["y"]));
    assert_eq!(error.field(), None);
    assert_eq!(RpcError::new(ErrorCode::INVALID_PARAMS, "x").field(), None);
}

#[test]
fn rpc_error_displays_its_message_and_code() {
    let error = RpcError::new(ErrorCode::CANCELLED, "cancelled");
    assert_eq!(error.to_string(), "cancelled (code 1002)");
}

#[test]
fn error_code_names_match_their_constants_and_unknown_codes_say_so() {
    assert_eq!(ErrorCode::MODEL_NOT_FOUND.name(), "MODEL_NOT_FOUND");
    assert_eq!(ErrorCode::PARSE_ERROR.name(), "PARSE_ERROR");
    assert_eq!(ErrorCode(4_242).name(), "UNKNOWN");
}

#[test]
fn error_code_playbook_codes_are_named_and_sit_in_the_1400_range() {
    let codes = [
        (ErrorCode::PLAYBOOK_NOT_FOUND, "PLAYBOOK_NOT_FOUND"),
        (ErrorCode::PLAYBOOK_EXISTS, "PLAYBOOK_EXISTS"),
        (ErrorCode::PLAYBOOK_IN_USE, "PLAYBOOK_IN_USE"),
        (ErrorCode::PLAYBOOK_NEEDS_TOOLS, "PLAYBOOK_NEEDS_TOOLS"),
        (ErrorCode::SUGGESTION_NOT_FOUND, "SUGGESTION_NOT_FOUND"),
        (ErrorCode::SUGGESTION_STALE, "SUGGESTION_STALE"),
    ];
    for (code, name) in codes {
        assert_eq!(code.name(), name);
        assert!((1_400..1_500).contains(&code.0), "{name} is {}", code.0);
    }
}

#[test]
fn error_code_integration_codes_are_named_and_sit_in_the_1500_range() {
    let codes = [
        (ErrorCode::INTEGRATION_EXISTS, "INTEGRATION_EXISTS"),
        (ErrorCode::INTEGRATION_NOT_FOUND, "INTEGRATION_NOT_FOUND"),
        (ErrorCode::INTEGRATION_FAILED, "INTEGRATION_FAILED"),
        (ErrorCode::TOOL_NAME_CONFLICT, "TOOL_NAME_CONFLICT"),
        (ErrorCode::INTEGRATION_IN_USE, "INTEGRATION_IN_USE"),
    ];
    for (code, name) in codes {
        assert_eq!(code.name(), name);
        assert!((1_500..1_600).contains(&code.0), "{name} is {}", code.0);
    }
}

#[test]
fn error_code_skill_codes_are_named_and_sit_in_the_1600_range() {
    let codes = [
        (ErrorCode::SKILL_NOT_FOUND, "SKILL_NOT_FOUND"),
        (ErrorCode::SKILL_EXISTS, "SKILL_EXISTS"),
        (ErrorCode::SKILL_IN_USE, "SKILL_IN_USE"),
    ];
    for (code, name) in codes {
        assert_eq!(code.name(), name);
        assert!((1_600..1_700).contains(&code.0), "{name} is {}", code.0);
    }
}

#[test]
fn error_code_run_finished_is_named_and_sits_with_the_run_codes() {
    assert_eq!(ErrorCode::RUN_FINISHED.name(), "RUN_FINISHED");
    assert!((1_200..1_300).contains(&ErrorCode::RUN_FINISHED.0));
}

#[test]
fn error_code_run_still_going_is_named_and_sits_with_the_run_codes() {
    assert_eq!(ErrorCode::RUN_STILL_GOING.name(), "RUN_STILL_GOING");
    assert!((1_200..1_300).contains(&ErrorCode::RUN_STILL_GOING.0));
}

#[test]
fn error_code_memory_codes_are_named_and_sit_in_the_1700_range() {
    assert_eq!(ErrorCode::MEMORY_NOT_FOUND.name(), "MEMORY_NOT_FOUND");
    assert!((1_700..1_800).contains(&ErrorCode::MEMORY_NOT_FOUND.0));
}

#[test]
fn error_code_workspace_codes_are_named_and_sit_in_the_1800_range() {
    let codes = [
        (ErrorCode::WORKSPACE_FILE_NOT_FOUND, "WORKSPACE_FILE_NOT_FOUND"),
        (ErrorCode::WORKSPACE_NOT_FOUND, "WORKSPACE_NOT_FOUND"),
        (ErrorCode::WORKSPACE_EXISTS, "WORKSPACE_EXISTS"),
        (ErrorCode::CHAT_NOT_FOUND, "CHAT_NOT_FOUND"),
    ];
    for (code, name) in codes {
        assert_eq!(code.name(), name);
        assert!((1_800..1_900).contains(&code.0), "{name}");
    }
}

#[test]
fn error_code_account_codes_are_named_and_sit_in_the_1900_range() {
    let codes = [
        (ErrorCode::NOT_SIGNED_IN, "NOT_SIGNED_IN"),
        (ErrorCode::SIGN_IN_FAILED, "SIGN_IN_FAILED"),
        (ErrorCode::CARPATHIAN_UNREACHABLE, "CARPATHIAN_UNREACHABLE"),
        (ErrorCode::LEVEL_NOT_FOUND, "LEVEL_NOT_FOUND"),
        (ErrorCode::APPLICATION_REFUSED, "APPLICATION_REFUSED"),
        (ErrorCode::READ_ONLY, "READ_ONLY"),
    ];
    for (code, name) in codes {
        assert_eq!(code.name(), name);
        assert!((1_900..2_000).contains(&code.0), "{name} is {}", code.0);
    }
}

#[test]
fn error_code_retired_access_required_code_is_not_reused() {
    // 1903 once meant a playbook needed a level the person didn't hold. Such a playbook is now
    // hidden, so the code is retired and must never mean something else.
    assert_eq!(ErrorCode(1_903).name(), "UNKNOWN");
    assert_ne!(ErrorCode::READ_ONLY.0, 1_903);
}

#[test]
fn error_code_every_code_a_method_lists_has_a_name() {
    for spec in crate::methods::CATALOG {
        for code in spec.errors {
            assert_ne!(code.name(), "UNKNOWN", "{} lists {}", spec.name, code.0);
        }
    }
}

#[test]
fn outcome_serializes_under_its_json_rpc_key() {
    let value = serde_json::to_value(Outcome::Result(json!(3))).unwrap();
    assert_eq!(value, json!({"result": 3}));
}
