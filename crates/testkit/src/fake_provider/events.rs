//! What the fake streams in each wire format: text, tool calls and the end of a reply, and
//! how it tells a request that carries tool results.

use serde_json::{Value, json};
use synevyr_protocol::methods::Wire;

use super::{INPUT_TOKENS, OUTPUT_TOKENS};

/// The event that opens a reply, for the wire formats that have one.
pub(super) fn opening(wire: Wire) -> Option<String> {
    let start = json!({ "type": "message_start", "message": { "usage": { "input_tokens": INPUT_TOKENS } } });
    (wire == Wire::Anthropic).then(|| format!("event: message_start\ndata: {start}\n\n"))
}

/// The events that stream `pieces` as a reply's text, a delta for each. Anthropic's deltas go
/// in one text block at `index`, opened and closed around them as Anthropic streams every
/// block. With no pieces there's no block, as for a reply that goes straight to its calls.
pub(super) fn text(wire: Wire, pieces: &[String], index: usize) -> Vec<String> {
    let deltas = pieces.iter().map(|piece| delta(wire, piece, index));
    if wire != Wire::Anthropic || pieces.is_empty() {
        return deltas.collect();
    }
    let block = json!({ "type": "text", "text": "" });
    let start = json!({ "type": "content_block_start", "index": index, "content_block": block });
    let stop = json!({ "type": "content_block_stop", "index": index });
    let start = frame(Some("content_block_start"), &start);
    let stop = frame(Some("content_block_stop"), &stop);
    std::iter::once(start).chain(deltas).chain([stop]).collect()
}

/// One piece of a reply's text. Anthropic's names the block at `index` it adds to.
fn delta(wire: Wire, text: &str, index: usize) -> String {
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => {
            format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": text } }] }))
        }
        Wire::Anthropic => {
            let delta = json!({ "type": "text_delta", "text": text });
            let event = json!({ "type": "content_block_delta", "index": index, "delta": delta });
            frame(Some("content_block_delta"), &event)
        }
        Wire::Gemini => format!(
            "data: {}\n\n",
            json!({ "candidates": [{ "content": { "role": "model", "parts": [{ "text": text }] } }] })
        ),
    }
}

/// The signature the fake puts on an Anthropic thinking block.
const THOUGHT_SIGNATURE: &str = "sig_thought";

/// The events that stream `thought` as a model's thinking, never as its text: OpenAI's
/// `reasoning_content` in two pieces, as DeepSeek streams it, an Anthropic thinking block at
/// index 0 in two pieces with its signature, or a Gemini part marked `thought`.
pub(super) fn thought(wire: Wire, thought: &str) -> Vec<String> {
    let (first, second) = halves(thought);
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => [first, second]
            .into_iter()
            .map(|piece| {
                let delta = json!({ "reasoning_content": piece });
                frame(None, &json!({ "choices": [{ "index": 0, "delta": delta }] }))
            })
            .collect(),
        Wire::Anthropic => {
            let delta = |delta: Value| {
                let event = json!({ "type": "content_block_delta", "index": 0, "delta": delta });
                frame(Some("content_block_delta"), &event)
            };
            let block = json!({ "type": "thinking", "thinking": "" });
            let start =
                json!({ "type": "content_block_start", "index": 0, "content_block": block });
            let stop = json!({ "type": "content_block_stop", "index": 0 });
            vec![
                frame(Some("content_block_start"), &start),
                delta(json!({ "type": "thinking_delta", "thinking": first })),
                delta(json!({ "type": "thinking_delta", "thinking": second })),
                delta(json!({ "type": "signature_delta", "signature": THOUGHT_SIGNATURE })),
                frame(Some("content_block_stop"), &stop),
            ]
        }
        Wire::Gemini => {
            let content =
                json!({ "role": "model", "parts": [{ "text": thought, "thought": true }] });
            vec![frame(None, &json!({ "candidates": [{ "content": content }] }))]
        }
    }
}

/// The events that call each tool in `calls`, by name with its arguments, the way each wire
/// format streams them. OpenAI and Anthropic stream each call's arguments in two pieces, so the
/// client has to put them back together. OpenAI's calls get the ids `call_<n>` and Anthropic's
/// `toolu_<n>`, its blocks starting at index `first_block`; Gemini's come without ids, as
/// Gemini sent them before Gemini 3, each with a thought signature `sig_<n>` the client must
/// send back on the same part.
pub(super) fn calls(wire: Wire, calls: &[(String, Value)], first_block: usize) -> Vec<String> {
    let numbered = calls.iter().enumerate();
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => numbered
            .flat_map(|(index, (name, arguments))| openai_call(index, name, arguments))
            .collect(),
        Wire::Anthropic => numbered
            .flat_map(|(index, (name, arguments))| {
                anthropic_call(index, first_block.saturating_add(index), name, arguments)
            })
            .collect(),
        Wire::Gemini => {
            let parts: Vec<Value> = numbered
                .map(|(index, (name, arguments))| {
                    let call = json!({ "name": name, "args": arguments });
                    json!({ "functionCall": call, "thoughtSignature": format!("sig_{index}") })
                })
                .collect();
            let content = json!({ "role": "model", "parts": parts });
            vec![frame(None, &json!({ "candidates": [{ "content": content }] }))]
        }
    }
}

fn openai_call(index: usize, name: &str, arguments: &Value) -> Vec<String> {
    let piece = |call: Value| {
        let delta = json!({ "tool_calls": [call] });
        frame(None, &json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": null }] }))
    };
    let text = arguments.to_string();
    let (first, second) = halves(&text);
    let id = format!("call_{index}");
    let function = json!({ "name": name, "arguments": "" });
    vec![
        piece(json!({ "index": index, "id": id, "type": "function", "function": function })),
        piece(json!({ "index": index, "function": { "arguments": first } })),
        piece(json!({ "index": index, "function": { "arguments": second } })),
    ]
}

/// The call at `position` of a reply, streamed as the content block at `index`.
fn anthropic_call(position: usize, index: usize, name: &str, arguments: &Value) -> Vec<String> {
    let input = |partial: &str| {
        let delta = json!({ "type": "input_json_delta", "partial_json": partial });
        let event = json!({ "type": "content_block_delta", "index": index, "delta": delta });
        frame(Some("content_block_delta"), &event)
    };
    let text = arguments.to_string();
    let (first, second) = halves(&text);
    let id = format!("toolu_{position}");
    let block = json!({ "type": "tool_use", "id": id, "name": name, "input": {} });
    let start = json!({ "type": "content_block_start", "index": index, "content_block": block });
    let stop = json!({ "type": "content_block_stop", "index": index });
    vec![
        frame(Some("content_block_start"), &start),
        input(first),
        input(second),
        frame(Some("content_block_stop"), &stop),
    ]
}

/// `text` cut in two near its middle, never inside a character.
fn halves(text: &str) -> (&str, &str) {
    let middle = (0..=text.len() / 2).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0);
    text.split_at_checked(middle).unwrap_or((text, ""))
}

/// One server-sent event, named when `name` is given.
fn frame(name: Option<&str>, data: &Value) -> String {
    name.map_or_else(
        || format!("data: {data}\n\n"),
        |name| format!("event: {name}\ndata: {data}\n\n"),
    )
}

/// The end of a reply, with the finish reason and token counts each wire format reports. A
/// reply that `called` tools finishes the way each format marks one. OpenAI's usage chunk
/// comes only when `request` asked for it with `stream_options.include_usage`, as OpenAI
/// documents.
pub(super) fn closing(wire: Wire, called: bool, request: &Value) -> String {
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => {
            let reason = if called { "tool_calls" } else { "stop" };
            let finish = json!({ "choices": [{ "delta": {}, "finish_reason": reason }] });
            let usage = json!({ "choices": [], "usage": {
                "prompt_tokens": INPUT_TOKENS, "completion_tokens": OUTPUT_TOKENS } });
            let asked =
                request.pointer("/stream_options/include_usage") == Some(&Value::Bool(true));
            let usage = if asked { frame(None, &usage) } else { String::new() };
            format!("data: {finish}\n\n{usage}data: [DONE]\n\n")
        }
        Wire::Anthropic => {
            let reason = if called { "tool_use" } else { "end_turn" };
            let delta = json!({ "type": "message_delta", "delta": { "stop_reason": reason },
                "usage": { "output_tokens": OUTPUT_TOKENS } });
            format!(
                "event: message_delta\ndata: {delta}\n\n\
                 event: message_stop\ndata: {{\"type\":\"message_stop\"}}\n\n"
            )
        }
        Wire::Gemini => format!(
            "data: {}\n\n",
            json!({
                "candidates": [{ "content": { "role": "model", "parts": [] }, "finishReason": "STOP" }],
                "usageMetadata": {
                    "promptTokenCount": INPUT_TOKENS, "candidatesTokenCount": OUTPUT_TOKENS },
            })
        ),
    }
}

/// Whether `request` sends back the results of tool calls, in `wire`'s format: an OpenAI
/// `tool` message, an Anthropic `tool_result` block or a Gemini `functionResponse` part.
pub(super) fn carries_results(wire: Wire, request: &Value) -> bool {
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => {
            entries(request, "/messages").any(|message| message.get("role") == Some(&json!("tool")))
        }
        Wire::Anthropic => entries(request, "/messages")
            .flat_map(|message| entries(message, "/content"))
            .any(|block| block.get("type") == Some(&json!("tool_result"))),
        Wire::Gemini => entries(request, "/contents")
            .flat_map(|content| entries(content, "/parts"))
            .any(|part| part.get("functionResponse").is_some()),
    }
}

/// Whether `request` offers the model any tools. Every wire format names the list `tools`.
pub(super) fn offers_tools(request: &Value) -> bool {
    entries(request, "/tools").next().is_some()
}

/// The items of the array at `pointer` in `value`, or none when there is no array there.
fn entries<'a>(value: &'a Value, pointer: &str) -> impl Iterator<Item = &'a Value> {
    value.pointer(pointer).and_then(Value::as_array).into_iter().flatten()
}
