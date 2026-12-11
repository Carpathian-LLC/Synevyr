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
    /// What the model that wrote this answer needs back with it in a later turn, such as
    /// DeepSeek's reasoning, as [`CompleteResult::echo`] gave it (protocol 1.5). Opaque: send
    /// it back unchanged. The daemon sends it on only to the provider and model that wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<String>,
}

/// Parameters of `session.complete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompleteParams {
    /// The model to use, as its id or `provider/id`. Optional when only one model can answer,
    /// or when the playbook names a model.
    #[serde(default)]
    pub model: Option<String>,
    /// The conversation so far, oldest first.
    pub messages: Vec<ChatMessage>,
    /// The playbook the model takes on: its instructions go first, and it's offered only the
    /// playbook's tools (protocol 1.5). `None` offers every tool, with no instructions added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
    /// The conversation this answer belongs to, an id the client keeps for it and replaces when
    /// the conversation is cleared (protocol 1.6). A standing approval given in one of its
    /// answers lasts into its later answers. `None` keeps each approval to this answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    /// The workspace the chat works in: its folder is the only one the model's file and code
    /// tools reach (protocol 1.6). Required: the daemon refuses a chat that names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<u64>,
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
    /// The model can't call tools, so it answered without them (protocol 1.4).
    #[serde(default)]
    pub no_tools: bool,
    /// What to send back as [`ChatMessage::echo`] on this answer's message in the next turn,
    /// when the model needs something back besides the text (protocol 1.5). Opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<String>,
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
