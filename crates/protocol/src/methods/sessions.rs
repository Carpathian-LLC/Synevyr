//! Routing a conversation to a model and streaming its reply.

use serde::{Deserialize, Serialize};

use crate::RequestId;

/// Who wrote a message in a conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Instructions for the model.
    System,
    /// The person or harness.
    User,
    /// The model.
    Assistant,
}

/// One message in a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Who wrote it.
    pub role: Role,
    /// What it says.
    pub content: String,
}

/// Parameters of `session.complete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompleteParams {
    /// The model to use, as its id or `provider/id`. Optional when only one model can answer.
    #[serde(default)]
    pub model: Option<String>,
    /// The conversation so far, oldest first.
    pub messages: Vec<ChatMessage>,
}

/// Result of `session.complete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompleteResult {
    /// The provider the daemon routed to.
    pub provider: String,
    /// The model that answered.
    pub model: String,
    /// The whole reply, the same text the deltas carried.
    pub text: String,
}

/// Parameters of `session.delta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaParams {
    /// The `session.complete` request this belongs to.
    pub request: RequestId,
    /// The next piece of the reply.
    pub text: String,
}

/// Parameters of `$/cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelParams {
    /// The request to stop.
    pub id: RequestId,
}
