use serde_json::json;

use super::*;

#[test]
fn header_value_plain_ascii_is_sent_as_is() {
    assert_eq!(header_value("us-west1"), "us-west1");
    assert_eq!(header_value("two words"), "two words");
}

#[test]
fn header_value_outside_plain_ascii_is_base64_between_markers() {
    assert_eq!(header_value("Hello, 世界"), "=?base64?SGVsbG8sIOS4lueVjA==?=");
    assert_eq!(header_value(" padded "), "=?base64?IHBhZGRlZCA=?=");
    assert_eq!(header_value("line1\nline2"), "=?base64?bGluZTEKbGluZTI=?=");
}

#[test]
fn header_value_that_looks_encoded_is_encoded_again() {
    assert_eq!(header_value("=?base64?literal?="), "=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?=");
}

#[test]
fn param_headers_nested_mark_records_its_path() {
    let schema = json!({ "type": "object", "properties": {
        "query": { "type": "string" },
        "options": { "type": "object", "properties": {
            "region": { "type": "string", "x-mcp-header": "Region" },
        } },
    } });

    let found = param_headers(&schema).unwrap();

    let region = ParamHeader {
        name: "Mcp-Param-Region".to_owned(),
        path: vec!["options".to_owned(), "region".to_owned()],
    };
    assert_eq!(found, vec![region]);
}

#[test]
fn param_headers_without_marks_is_empty() {
    let schema = json!({ "type": "object", "properties": { "q": { "type": "string" } } });

    assert_eq!(param_headers(&schema).unwrap(), Vec::new());
}

#[test]
fn param_headers_number_mark_is_refused() {
    let schema =
        json!({ "properties": { "amount": { "type": "number", "x-mcp-header": "Amount" } } });

    let refused = param_headers(&schema).unwrap_err();

    assert!(refused.contains("amount is number"), "{refused}");
}

#[test]
fn param_headers_name_not_a_token_is_refused() {
    let schema =
        json!({ "properties": { "a": { "type": "string", "x-mcp-header": "Two Words" } } });

    assert!(param_headers(&schema).is_err());
}

#[test]
fn param_headers_same_name_twice_in_any_case_is_refused() {
    let schema = json!({ "properties": {
        "a": { "type": "string", "x-mcp-header": "Region" },
        "b": { "type": "string", "x-mcp-header": "REGION" },
    } });

    assert!(param_headers(&schema).is_err());
}

#[test]
fn param_headers_mark_inside_items_is_refused() {
    let schema = json!({ "properties": { "list": {
        "type": "array",
        "items": { "type": "string", "x-mcp-header": "Item" },
    } } });

    let refused = param_headers(&schema).unwrap_err();

    assert!(refused.contains("outside a chain of properties"), "{refused}");
}

#[test]
fn param_headers_property_named_like_the_mark_is_not_a_mark() {
    let schema = json!({ "properties": { "x-mcp-header": { "type": "string" } } });

    assert_eq!(param_headers(&schema).unwrap(), Vec::new());
}

#[test]
fn param_values_each_scalar_becomes_its_header() {
    let header = |name: &str, key: &str| ParamHeader {
        name: format!("Mcp-Param-{name}"),
        path: vec![key.to_owned()],
    };
    let headers = [header("Region", "region"), header("Count", "count"), header("Dry", "dry")];

    let values = param_values(&headers, &json!({ "region": "東京", "count": 3, "dry": false }));

    let expected = [
        ("Mcp-Param-Region", "=?base64?5p2x5Lqs?="),
        ("Mcp-Param-Count", "3"),
        ("Mcp-Param-Dry", "false"),
    ];
    let expected: Vec<_> =
        expected.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    assert_eq!(values, expected);
}

#[test]
fn param_values_absent_or_null_sends_no_header() {
    let headers = [
        ParamHeader { name: "Mcp-Param-A".to_owned(), path: vec!["a".to_owned()] },
        ParamHeader { name: "Mcp-Param-B".to_owned(), path: vec!["b".to_owned()] },
    ];

    assert_eq!(param_values(&headers, &json!({ "b": null })), Vec::new());
}
