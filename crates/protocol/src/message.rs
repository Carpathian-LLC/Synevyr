//! JSON-RPC 2.0 messages and how they travel: one JSON object per line.

mod code;
#[cfg(test)]
mod tests;

pub use code::ErrorCode;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ProtocolError;

/// The JSON-RPC version every message carries.
pub const JSONRPC: &str = "2.0";

/// The longest line either end reads. A conversation with long context fits well inside it,
/// and a runaway peer can't make the other end buffer without bound.
pub const MAX_LINE: usize = 16 * 1024 * 1024;

/// The key in an error's `data` that holds the JSON Pointer to the param that is wrong.
const FIELD: &str = "field";

/// Identifies a request so its response, its progress and a cancellation can find it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    /// The form Synevyr's own clients send.
    Number(u64),
    /// The form some JSON-RPC libraries send.
    Text(String),
}

/// A call that expects a response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// Always `"2.0"`.
    pub jsonrpc: String,
    /// Chosen by the caller, unique among its requests in flight.
    pub id: RequestId,
    /// One of the names in [`crate::methods`].
    pub method: String,
    /// The method's parameters, an empty object when it takes none.
    #[serde(default)]
    pub params: Value,
}

/// A one-way message: progress, streamed output, or a cancellation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    /// Always `"2.0"`.
    pub jsonrpc: String,
    /// One of the notification names in [`crate::methods`].
    pub method: String,
    /// The notification's parameters.
    #[serde(default)]
    pub params: Value,
}

/// The answer to one request: its result or its error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    /// Always `"2.0"`.
    pub jsonrpc: String,
    /// The request this answers. Absent only when the request was too broken to read its id.
    pub id: Option<RequestId>,
    /// What happened.
    #[serde(flatten)]
    pub outcome: Outcome,
}

/// A response carries exactly one of these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// The method's result.
    Result(Value),
    /// Why the method failed.
    Error(RpcError),
}

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("{message} (code {})", code.0)]
pub struct RpcError {
    /// What kind of failure.
    pub code: ErrorCode,
    /// What failed and, when there's something to do, what to do next.
    pub message: String,
    /// Detail a client can act on, such as the models that do exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcError {
    /// An error with a code and a message.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), data: None }
    }

    /// The same error, carrying `data` for the client.
    #[must_use]
    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }

    /// An error with `code` that is about one param, naming it so a client can show `message`
    /// on that input. `field` is a JSON Pointer (RFC 6901) into the request's params, such as
    /// `/name` or `/steps/2/name`, and travels as `data: {"field": "/name"}`.
    #[must_use]
    pub fn with_field(code: ErrorCode, field: &str, message: impl Into<String>) -> Self {
        Self::new(code, message).with_data(json!({ FIELD: field }))
    }

    /// An `INVALID_PARAMS` error that names the one param that is wrong, built with
    /// [`RpcError::with_field`].
    #[must_use]
    pub fn invalid_field(field: &str, message: impl Into<String>) -> Self {
        Self::with_field(ErrorCode::INVALID_PARAMS, field, message)
    }

    /// The JSON Pointer of the param an error is about, whatever its code, or `None` when the
    /// error names no param.
    #[must_use]
    pub fn field(&self) -> Option<&str> {
        self.data.as_ref()?.get(FIELD)?.as_str()
    }
}

impl Request {
    /// A request for `method` with `params`.
    #[must_use]
    pub fn new(id: RequestId, method: &str, params: Value) -> Self {
        Self { jsonrpc: JSONRPC.to_owned(), id, method: method.to_owned(), params }
    }
}

impl Notification {
    /// A notification for `method` with `params`.
    #[must_use]
    pub fn new(method: &str, params: Value) -> Self {
        Self { jsonrpc: JSONRPC.to_owned(), method: method.to_owned(), params }
    }
}

impl Response {
    /// A successful response to `id`.
    #[must_use]
    pub fn ok(id: RequestId, result: Value) -> Self {
        Self { jsonrpc: JSONRPC.to_owned(), id: Some(id), outcome: Outcome::Result(result) }
    }

    /// A failed response to `id`, or to an unreadable request when `id` is `None`.
    #[must_use]
    pub fn err(id: Option<RequestId>, error: RpcError) -> Self {
        Self { jsonrpc: JSONRPC.to_owned(), id, outcome: Outcome::Error(error) }
    }
}

/// Any message on the wire.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// A call expecting a response.
    Request(Request),
    /// A one-way message.
    Notification(Notification),
    /// An answer to a request.
    Response(Response),
}

impl Message {
    /// Reads one line off the wire.
    ///
    /// # Errors
    ///
    /// Fails when the line is not JSON or not a JSON-RPC 2.0 message.
    pub fn parse(line: &str) -> Result<Self, ProtocolError> {
        let value: Value =
            serde_json::from_str(line).map_err(|e| ProtocolError::Malformed(e.to_string()))?;
        if value.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC) {
            return Err(ProtocolError::Malformed("missing \"jsonrpc\": \"2.0\"".to_owned()));
        }
        let malformed = |e: serde_json::Error| ProtocolError::Malformed(e.to_string());
        match (value.get("method").is_some(), value.get("id").is_some()) {
            (true, true) => serde_json::from_value(value).map(Self::Request).map_err(malformed),
            (true, false) => {
                serde_json::from_value(value).map(Self::Notification).map_err(malformed)
            }
            (false, _) => serde_json::from_value(value).map(Self::Response).map_err(malformed),
        }
    }
}

/// One message as a line ready for the wire, newline included.
///
/// # Errors
///
/// Fails only when `message` can't be represented as JSON.
pub fn encode<T: Serialize>(message: &T) -> Result<String, ProtocolError> {
    let mut line =
        serde_json::to_string(message).map_err(|e| ProtocolError::Malformed(e.to_string()))?;
    line.push('\n');
    Ok(line)
}

/// Reads a method's typed parameters or result out of `value`.
///
/// # Errors
///
/// Fails when `value` doesn't have the shape `method` defines.
pub fn decode<T: DeserializeOwned>(method: &str, value: Value) -> Result<T, ProtocolError> {
    serde_json::from_value(value)
        .map_err(|e| ProtocolError::Shape { method: method.to_owned(), reason: e.to_string() })
}

/// A method's typed parameters or result as a JSON value.
///
/// # Errors
///
/// Fails only when `value` can't be represented as JSON.
pub fn to_value<T: Serialize>(method: &str, value: &T) -> Result<Value, ProtocolError> {
    serde_json::to_value(value)
        .map_err(|e| ProtocolError::Shape { method: method.to_owned(), reason: e.to_string() })
}
