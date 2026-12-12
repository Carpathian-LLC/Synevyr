//! What a conversation with a model holds once tools are in it: the tools it's offered, the
//! calls it makes, and the results sent back. Each wire format renders these its own way.

use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role, Wire};

/// One completion to ask for: the model, the conversation so far, and the tools it may call.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The model's id at its provider.
    pub model: &'a str,
    /// The conversation, oldest turn first.
    pub turns: &'a [Turn],
    /// The tools the model may call. Empty sends a request with no tools in it at all.
    pub tools: &'a [ToolSpec],
}

/// A tool offered to a model.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    /// The name the model calls it by.
    pub name: String,
    /// What it does, in words the model reads to decide when to call it.
    pub description: String,
    /// The JSON Schema its arguments follow.
    pub input_schema: Value,
}

/// One call a model made.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// The id its result answers to. Gemini can leave a call without one, so Synevyr gives
    /// such a call `call_<n>`, its position in the reply.
    pub id: String,
    /// The tool it calls.
    pub name: String,
    /// The arguments, an object when the model followed its wire format. Text that isn't
    /// JSON is kept as a string, so the model can be told its arguments were malformed.
    pub arguments: Value,
}

/// What one call returned, to send back to the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutcome {
    /// The id of the call it answers.
    pub call_id: String,
    /// The tool that ran, which Gemini needs alongside the id.
    pub name: String,
    /// What the tool returned, or why it failed.
    pub content: String,
    /// The tool ran and failed.
    pub is_error: bool,
}

/// One turn of a conversation.
#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    /// A message of text alone: instructions, the person, or an answer that called no tool.
    Message(ChatMessage),
    /// An assistant turn that called tools.
    Calls(CallTurn),
    /// The results of the calls the turn before made, one per call.
    Results(Vec<ToolOutcome>),
}

/// An assistant turn that called tools.
#[derive(Debug, Clone, PartialEq)]
pub struct CallTurn {
    /// Any text the model wrote around its calls.
    pub text: String,
    /// The calls, in the order the model made them.
    pub calls: Vec<ToolCall>,
    /// The content the provider sent, when it must get it back unchanged.
    pub(super) echo: Option<Echo>,
}

/// A reply's content exactly as one wire format's provider sent it, kept for the providers
/// that need it back in a tool-use turn: Anthropic its thinking blocks with their signatures,
/// Gemini each thought signature on the part it came on, and an OpenAI-format server the
/// reasoning it streamed, as DeepSeek documents. A turn sent to the same wire format sends
/// this rather than a copy rebuilt from text and calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Echo {
    /// The wire format the content is in.
    pub wire: Wire,
    /// Anthropic's content blocks or Gemini's parts, in the order they came, or for the OpenAI
    /// format one object of the reasoning fields the server streamed.
    pub content: Vec<Value>,
}

impl CallTurn {
    /// A turn of `calls` and any `text` around them, as when the conversation is rebuilt from
    /// a record. Every wire format renders it from these alone.
    #[must_use]
    pub fn new(text: String, calls: Vec<ToolCall>) -> Self {
        Self { text, calls, echo: None }
    }

    /// A turn of `calls` and any `text` around them, with the content the provider sent for
    /// it, as kept with the round it came in.
    #[must_use]
    pub fn with_echo(text: String, calls: Vec<ToolCall>, echo: Option<Echo>) -> Self {
        Self { text, calls, echo }
    }

    /// The content `wire`'s provider sent for this turn, when it came from that wire format.
    pub(super) fn echo(&self, wire: Wire) -> Option<&[Value]> {
        self.echo.as_ref().filter(|echo| echo.wire == wire).map(|echo| echo.content.as_slice())
    }
}

/// The text of each system message in `turns`, in order. Every wire format sends these as one
/// system instruction, since some models read only the first system message they're sent.
pub(super) fn system_texts(turns: &[Turn]) -> Vec<&str> {
    turns
        .iter()
        .filter_map(|turn| match turn {
            Turn::Message(message) if message.role == Role::System => {
                Some(message.content.as_str())
            }
            Turn::Message(_) | Turn::Calls(_) | Turn::Results(_) => None,
        })
        .collect()
}

/// A call's arguments from the text the provider streamed. No text means no arguments, as
/// Anthropic documents for a tool that takes none.
pub(super) fn arguments_from(text: &str) -> Value {
    if text.trim().is_empty() {
        return json!({});
    }
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()))
}

/// The arguments as the text OpenAI's format carries them, the inverse of [`arguments_from`].
pub(super) fn arguments_text(arguments: &Value) -> String {
    arguments.as_str().map_or_else(|| arguments.to_string(), str::to_owned)
}

/// The arguments as the object Anthropic's `input` and Gemini's `args` must be. Arguments that
/// aren't an object, such as text cut off before its JSON closed, go back as an empty object,
/// since both formats refuse a request with anything else there.
pub(super) fn arguments_object(arguments: &Value) -> Value {
    if arguments.is_object() { arguments.clone() } else { json!({}) }
}
