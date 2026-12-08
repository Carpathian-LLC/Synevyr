//! The script a fake provider answers completions by.

use serde_json::{Value, json};

/// How the fake answers a completion request.
#[derive(Debug, Clone)]
pub enum Reply {
    /// Stream these pieces, then end the reply.
    Text(Vec<String>),
    /// Answer completions with this HTTP status and body; model listings still succeed, unless
    /// [`crate::FakeProvider::refuse_model_listings`] says otherwise.
    Status(u16, String),
    /// Answer every request, model listings included, with `401`, as for a rejected key.
    RejectKey,
    /// Stream these pieces, then hold the connection open until the client hangs up.
    Hold(Vec<String>),
    /// Stream these pieces, then close without the wire's end marker, as a dropped stream does.
    CutOff(Vec<String>),
    /// Call these tools in one reply, each by name with its arguments. A request that sends
    /// back tool results gets `answer` streamed as text instead, so one fake plays both rounds
    /// of a tool call.
    Calls {
        /// The text pieces streamed before the calls, as a model says what it's about to do.
        said: Vec<String>,
        /// Each tool's name and arguments, in the order the reply calls them.
        calls: Vec<(String, Value)>,
        /// The text pieces streamed once the results arrive.
        answer: Vec<String>,
    },
    /// Call these tools in every reply, results or not, as a model that never stops calling.
    CallsEveryTime(Vec<(String, Value)>),
    /// Refuse a request that offers tools with `400`, as Ollama refuses tools for a model
    /// without tool support. A request without tools gets these pieces streamed.
    RefusesTools(Vec<String>),
}

impl Reply {
    /// A model working out six sevens: it calls `math_calculate` with `6*7`, then answers
    /// "It is 42." once the result comes back.
    #[must_use]
    pub fn six_sevens() -> Self {
        let calls = vec![call("math_calculate", json!({ "expression": "6*7" }))];
        Self::calls_then_answers(calls, "It is 42.")
    }

    /// A model that says nothing first, makes `calls`, each built with [`call`], then streams
    /// `answer` in one piece once the results come back.
    #[must_use]
    pub fn calls_then_answers(calls: Vec<(String, Value)>, answer: &str) -> Self {
        Self::Calls { said: vec![], calls, answer: vec![answer.to_owned()] }
    }
}

/// One call for [`Reply::Calls`]: the tool by the name the model sees, with `arguments`.
#[must_use]
pub fn call(tool: &str, arguments: Value) -> (String, Value) {
    (tool.to_owned(), arguments)
}
