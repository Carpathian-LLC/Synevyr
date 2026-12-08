//! What one read from a server holds: a JSON-RPC message, or a batch of them. MCP 2025-03-26
//! lets a server send a JSON array of messages anywhere it could send one, so every place
//! that reads a server's messages reads them through here.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::{Message, ProtocolError};

/// Every message in `text`, in order: a batch's elements, or the one message it holds. An
/// element that isn't a message is an error of its own, so the rest still count.
pub(super) fn messages(text: &str) -> Vec<Result<Message, ProtocolError>> {
    if !text.trim_start().starts_with('[') {
        return vec![Message::parse(text)];
    }
    match serde_json::from_str::<Vec<Value>>(text) {
        Ok(batch) => batch.iter().map(|message| Message::parse(&message.to_string())).collect(),
        Err(e) => vec![Err(ProtocolError::Malformed(e.to_string()))],
    }
}
