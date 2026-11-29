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
