//! What an answer carries into a later chat turn besides its text. A chat's client keeps only
//! each answer's text, yet DeepSeek, with tools, refuses a request unless every earlier
//! assistant message has its `reasoning_content` back. So `session.complete` returns that
//! reasoning with the answer as an opaque echo, the client sends it back on the answer's
//! message, and only the provider and model that wrote it get it back.

use serde::{Deserialize, Serialize};
use synevyr_protocol::methods::{ChatMessage, Role, Wire};

use super::{Completion, Echo, Turn, openai};

/// What goes between two rounds' reasoning.
const SEPARATOR: &str = "\n\n";

/// An answer's echo, as the client holds it.
#[derive(Debug, Serialize, Deserialize)]
struct Carried {
    /// The provider that wrote the answer.
    provider: String,
    /// The model there that wrote it.
    model: String,
    /// The reasoning each round of the answer streamed, a blank line between two.
    reasoning: String,
}

/// The echo `session.complete` returns with an answer `provider`'s `model` wrote: the reasoning
/// each round streamed as an OpenAI-format server's `reasoning_content`, `turns` holding the
/// rounds that called tools and `last` the round that answered. `None` when no round streamed
/// any.
#[must_use]
pub fn carried(turns: &[Turn], last: &Completion, provider: &str, model: &str) -> Option<String> {
    let rounds = turns.iter().filter_map(|turn| match turn {
        Turn::Calls(calls) => calls.echo.as_ref(),
        Turn::Message(_) | Turn::Results(_) => None,
    });
    let reasoning: Vec<&str> =
        rounds.chain(last.echo.as_ref()).filter_map(later_reasoning).collect();
    if reasoning.is_empty() {
        return None;
    }
    let carried = Carried {
        provider: provider.to_owned(),
        model: model.to_owned(),
        reasoning: reasoning.join(SEPARATOR),
    };
    serde_json::to_string(&carried).ok()
}

/// The turn `message`, from the conversation a client sent, becomes for `provider`'s `model`.
/// An answer with no text is left out, since Anthropic refuses an assistant message with
/// nothing in it. An echo goes on only to the model that wrote it: one from another model, on
/// a message that isn't an answer, or that doesn't read as an echo is dropped.
#[must_use]
pub fn turn_of(mut message: ChatMessage, provider: &str, model: &str) -> Option<Turn> {
    let answer = message.role == Role::Assistant;
    if answer && message.content.is_empty() {
        return None;
    }
    let written = carried_of(&message)
        .is_some_and(|carried| carried.provider == provider && carried.model == model);
    if !(answer && written) {
        message.echo = None;
    }
    Some(Turn::Message(message))
}

/// The reasoning to send back on `message`, an answer whose echo [`turn_of`] kept.
pub(super) fn reasoning_of(message: &ChatMessage) -> Option<String> {
    carried_of(message).map(|carried| carried.reasoning)
}

/// The echo on `message`, when it reads as one.
fn carried_of(message: &ChatMessage) -> Option<Carried> {
    serde_json::from_str(message.echo.as_deref()?).ok()
}

/// The reasoning in `echo`, when its wire format streams reasoning a later turn needs back.
fn later_reasoning(echo: &Echo) -> Option<&str> {
    match echo.wire {
        Wire::OpenAi | Wire::AzureOpenAi => openai::reasoning(&echo.content),
        // Anthropic documents dropping earlier turns' thinking blocks as allowed, and Gemini
        // checks thought signatures only in the current turn.
        Wire::Anthropic | Wire::Gemini => None,
    }
}
