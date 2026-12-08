use serde_json::json;
use synevyr_protocol::ErrorCode;

use super::{ADD_SHAPE, add_params};

#[test]
fn add_params_of_a_shape_it_cant_read_fails_without_repeating_the_value() {
    let server = json!({ "kind": "stdio", "command": "/bin/files", "env": "TOKEN=token-abcdefgh" });
    let error = add_params(json!({ "name": "docs", "server": server })).unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (ErrorCode::INVALID_PARAMS, ADD_SHAPE));
}

#[test]
fn add_params_of_a_whole_server_reads_it() {
    let server = json!({ "kind": "http", "url": "https://mcp.example.com/mcp", "key": "k" });
    let params = add_params(json!({ "name": "docs", "server": server })).unwrap();
    assert_eq!(params.name, "docs");
}
