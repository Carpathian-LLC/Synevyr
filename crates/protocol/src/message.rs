//! JSON-RPC 2.0 messages and how they travel: one JSON object per line.

#[cfg(test)]
mod tests;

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

/// A JSON-RPC error code. The negative range is JSON-RPC's own; Synevyr's start at 1000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ErrorCode(pub i32);

impl ErrorCode {
    /// The line is not JSON.
    pub const PARSE_ERROR: Self = Self(-32_700);
    /// The JSON is not a JSON-RPC request.
    pub const INVALID_REQUEST: Self = Self(-32_600);
    /// No such method.
    pub const METHOD_NOT_FOUND: Self = Self(-32_601);
    /// The parameters don't match the method.
    pub const INVALID_PARAMS: Self = Self(-32_602);
    /// The daemon failed in a way the caller can't fix.
    pub const INTERNAL: Self = Self(-32_603);
    /// The client and daemon share no protocol version.
    pub const VERSION_UNSUPPORTED: Self = Self(1_000);
    /// A method was called before `protocol.version`.
    pub const NOT_NEGOTIATED: Self = Self(1_001);
    /// The request was cancelled before it finished.
    pub const CANCELLED: Self = Self(1_002);
    /// No provider is configured, so nothing can answer.
    pub const NO_PROVIDER: Self = Self(1_100);
    /// No configured provider offers the requested model.
    pub const MODEL_NOT_FOUND: Self = Self(1_101);
    /// More than one model could answer and the request named none.
    pub const MODEL_REQUIRED: Self = Self(1_102);
    /// The catalog has no entry with that id.
    pub const UNKNOWN_CATALOG_ENTRY: Self = Self(1_103);
    /// A provider with that name is already configured.
    pub const PROVIDER_EXISTS: Self = Self(1_104);
    /// No provider with that name is configured.
    pub const PROVIDER_NOT_FOUND: Self = Self(1_105);
    /// The provider could not be reached, refused the key, or answered with an error.
    pub const PROVIDER_FAILED: Self = Self(1_106);
    /// The provider needs an API key and none was given.
    pub const KEY_REQUIRED: Self = Self(1_107);
    /// No workflow with that name is saved.
    pub const WORKFLOW_NOT_FOUND: Self = Self(1_200);
    /// No run with that number exists.
    pub const RUN_NOT_FOUND: Self = Self(1_201);
    /// The run isn't waiting for an approval.
    pub const RUN_NOT_WAITING: Self = Self(1_202);
    /// Another workflow is already saved under that name.
    pub const WORKFLOW_EXISTS: Self = Self(1_203);
    /// The run has finished, so there's nothing left to steer.
    pub const RUN_FINISHED: Self = Self(1_204);
    /// No hook has that id.
    pub const HOOK_NOT_FOUND: Self = Self(1_205);
    /// No tool with that name exists.
    pub const TOOL_NOT_FOUND: Self = Self(1_300);
    /// No tool call with that id is waiting for a decision: it was decided, or it stopped.
    pub const CALL_NOT_WAITING: Self = Self(1_301);
    /// The grade is below the lowest grade the tool can run at.
    pub const GRADE_BELOW_FLOOR: Self = Self(1_302);
    /// The model kept calling tools past the most rounds one answer may take.
    pub const ROUND_LIMIT: Self = Self(1_303);
    /// No playbook with that name is saved.
    pub const PLAYBOOK_NOT_FOUND: Self = Self(1_400);
    /// Another playbook is already saved under that name.
    pub const PLAYBOOK_EXISTS: Self = Self(1_401);
    /// A saved workflow's step uses the playbook, so it can't be deleted.
    pub const PLAYBOOK_IN_USE: Self = Self(1_402);
    /// The playbook offers tools and the model can't call them.
    pub const PLAYBOOK_NEEDS_TOOLS: Self = Self(1_403);
    /// No playbook suggestion has that id: it was kept, discarded, or never made.
    pub const SUGGESTION_NOT_FOUND: Self = Self(1_404);
    /// The playbook changed after the suggestion was made, so keeping it would undo that
    /// change.
    pub const SUGGESTION_STALE: Self = Self(1_405);
    /// Another integration is already connected under that name.
    pub const INTEGRATION_EXISTS: Self = Self(1_500);
    /// No integration with that name is connected.
    pub const INTEGRATION_NOT_FOUND: Self = Self(1_501);
    /// The integration's server couldn't be started or reached, refused, or broke the
    /// protocol.
    pub const INTEGRATION_FAILED: Self = Self(1_502);
    /// A tool the server offers would take a name another tool already has.
    pub const TOOL_NAME_CONFLICT: Self = Self(1_503);
    /// A saved playbook offers one of the integration's tools, so it can't be removed.
    pub const INTEGRATION_IN_USE: Self = Self(1_504);
    /// No skill with that name is saved.
    pub const SKILL_NOT_FOUND: Self = Self(1_600);
    /// Another skill is already saved under that name.
    pub const SKILL_EXISTS: Self = Self(1_601);
    /// A playbook includes the skill, so it can't be deleted.
    pub const SKILL_IN_USE: Self = Self(1_602);
    /// No memory has that id.
    pub const MEMORY_NOT_FOUND: Self = Self(1_700);
    /// No file is at that path in the workspace.
    pub const WORKSPACE_FILE_NOT_FOUND: Self = Self(1_800);
    /// The person isn't signed in to a Carpathian account.
    pub const NOT_SIGNED_IN: Self = Self(1_900);
    /// Signing in to Carpathian didn't finish: the person declined, the time limit passed, or
    /// Carpathian's answer broke the sign-in's rules.
    pub const SIGN_IN_FAILED: Self = Self(1_901);
    /// Carpathian couldn't be reached, and what the daemon last heard is too old to trust.
    pub const CARPATHIAN_UNREACHABLE: Self = Self(1_902);
    // 1_903 meant a playbook needed a level the person didn't hold. Such a playbook is now
    // hidden and answers as not found, so the code is retired and never reused.
    /// No access level has that id.
    pub const LEVEL_NOT_FOUND: Self = Self(1_904);
    /// Carpathian refused the application, with its reason as the message.
    pub const APPLICATION_REFUSED: Self = Self(1_905);
    /// The playbook or skill came from Carpathian, so it can be used but not changed or deleted.
    pub const READ_ONLY: Self = Self(1_906);

    /// The constant's name, as the method index and SDKs spell it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::PARSE_ERROR => "PARSE_ERROR",
            Self::INVALID_REQUEST => "INVALID_REQUEST",
            Self::METHOD_NOT_FOUND => "METHOD_NOT_FOUND",
            Self::INVALID_PARAMS => "INVALID_PARAMS",
            Self::INTERNAL => "INTERNAL",
            Self::VERSION_UNSUPPORTED => "VERSION_UNSUPPORTED",
            Self::NOT_NEGOTIATED => "NOT_NEGOTIATED",
            Self::CANCELLED => "CANCELLED",
            Self::NO_PROVIDER => "NO_PROVIDER",
            Self::MODEL_NOT_FOUND => "MODEL_NOT_FOUND",
            Self::MODEL_REQUIRED => "MODEL_REQUIRED",
            Self::UNKNOWN_CATALOG_ENTRY => "UNKNOWN_CATALOG_ENTRY",
            Self::PROVIDER_EXISTS => "PROVIDER_EXISTS",
            Self::PROVIDER_NOT_FOUND => "PROVIDER_NOT_FOUND",
            Self::PROVIDER_FAILED => "PROVIDER_FAILED",
            Self::KEY_REQUIRED => "KEY_REQUIRED",
            Self::WORKFLOW_NOT_FOUND => "WORKFLOW_NOT_FOUND",
            Self::RUN_NOT_FOUND => "RUN_NOT_FOUND",
            Self::RUN_NOT_WAITING => "RUN_NOT_WAITING",
            Self::WORKFLOW_EXISTS => "WORKFLOW_EXISTS",
            Self::RUN_FINISHED => "RUN_FINISHED",
            Self::HOOK_NOT_FOUND => "HOOK_NOT_FOUND",
            Self::TOOL_NOT_FOUND => "TOOL_NOT_FOUND",
            Self::CALL_NOT_WAITING => "CALL_NOT_WAITING",
            Self::GRADE_BELOW_FLOOR => "GRADE_BELOW_FLOOR",
            Self::ROUND_LIMIT => "ROUND_LIMIT",
            Self::PLAYBOOK_NOT_FOUND => "PLAYBOOK_NOT_FOUND",
            Self::PLAYBOOK_EXISTS => "PLAYBOOK_EXISTS",
            Self::PLAYBOOK_IN_USE => "PLAYBOOK_IN_USE",
            Self::PLAYBOOK_NEEDS_TOOLS => "PLAYBOOK_NEEDS_TOOLS",
            Self::SUGGESTION_NOT_FOUND => "SUGGESTION_NOT_FOUND",
            Self::SUGGESTION_STALE => "SUGGESTION_STALE",
            Self::INTEGRATION_EXISTS => "INTEGRATION_EXISTS",
            Self::INTEGRATION_NOT_FOUND => "INTEGRATION_NOT_FOUND",
            Self::INTEGRATION_FAILED => "INTEGRATION_FAILED",
            Self::TOOL_NAME_CONFLICT => "TOOL_NAME_CONFLICT",
            Self::INTEGRATION_IN_USE => "INTEGRATION_IN_USE",
            Self::SKILL_NOT_FOUND => "SKILL_NOT_FOUND",
            Self::SKILL_EXISTS => "SKILL_EXISTS",
            Self::SKILL_IN_USE => "SKILL_IN_USE",
            Self::MEMORY_NOT_FOUND => "MEMORY_NOT_FOUND",
            Self::WORKSPACE_FILE_NOT_FOUND => "WORKSPACE_FILE_NOT_FOUND",
            Self::NOT_SIGNED_IN => "NOT_SIGNED_IN",
            Self::SIGN_IN_FAILED => "SIGN_IN_FAILED",
            Self::CARPATHIAN_UNREACHABLE => "CARPATHIAN_UNREACHABLE",
            Self::LEVEL_NOT_FOUND => "LEVEL_NOT_FOUND",
            Self::APPLICATION_REFUSED => "APPLICATION_REFUSED",
            Self::READ_ONLY => "READ_ONLY",
            Self(_) => "UNKNOWN",
        }
    }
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
