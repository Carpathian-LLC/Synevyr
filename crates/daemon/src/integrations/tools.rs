//! The tools a server offers and what calling one returns, read from the server's JSON.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::Deserialize;
use serde_json::Value;
use synevyr_protocol::hidden::{Hidden, hidden, is_format_or_ignorable};

use crate::cut::cap_chars;

/// The most characters of a tool's name a reason it's left out repeats, MCP's own limit on a
/// name. The warning keeps only the start of what a server sent, so a longer name would push
/// out the character the reason names.
const NAME_SHOWN: usize = 128;

/// One tool a server offers. Everything here comes from the server and is untrusted.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// The name `call_tool` takes, unique within its server.
    pub name: String,
    /// A name for people to read, when the server gives one.
    #[serde(default)]
    pub title: Option<String>,
    /// What the server says the tool does.
    #[serde(default)]
    pub description: Option<String>,
    /// The JSON Schema its arguments follow.
    pub input_schema: Value,
    /// What the server claims about the tool's effects.
    #[serde(default)]
    pub annotations: ToolAnnotations,
}

/// What a server claims about a tool's effects. These are hints the server wrote, so they're
/// shown to people and never used to decide what a tool may do. `None` means the server
/// didn't say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ToolAnnotations {
    /// The tool only reads.
    #[serde(default, rename = "readOnlyHint")]
    pub read_only: Option<bool>,
    /// The tool may delete or overwrite.
    #[serde(default, rename = "destructiveHint")]
    pub destructive: Option<bool>,
    /// Calling it twice with the same arguments does no more than calling it once.
    #[serde(default, rename = "idempotentHint")]
    pub idempotent: Option<bool>,
    /// The tool reaches beyond the server, such as the web.
    #[serde(default, rename = "openWorldHint")]
    pub open_world: Option<bool>,
}

/// What one tool call returned.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    /// The content, in the server's order.
    pub content: Vec<Content>,
    /// The tool ran and failed. The content says why, in words a model can act on.
    pub is_error: bool,
    /// The machine-readable result, when the tool gives one.
    pub structured: Option<Value>,
}

/// One piece of a tool's result. Text is kept whole. Anything else is described by its type
/// and size rather than dropped, so nothing a tool returns disappears without a trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Text, kept as sent.
    Text(String),
    /// An image, audio, a resource or a type Synevyr doesn't know.
    Described {
        /// The type the server gave, such as `image`.
        kind: String,
        /// Its media type, such as `image/png`, when the server gave one.
        mime_type: Option<String>,
        /// Its size in bytes, decoded when it was sent as base64.
        bytes: usize,
        /// Where it lives, for links and resources.
        uri: Option<String>,
    },
}

impl fmt::Display for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Described { kind, mime_type, bytes, uri } => {
                write!(f, "[{kind}")?;
                for detail in [mime_type, uri].into_iter().flatten() {
                    write!(f, ", {detail}")?;
                }
                write!(f, ", {bytes} bytes]")
            }
        }
    }
}

/// One page of `tools/list`: the tools on it and the cursor for the next page, if any.
pub(super) fn parse_page(result: &Value) -> Result<(Vec<Value>, Option<String>), String> {
    let tools = result
        .get("tools")
        .and_then(Value::as_array)
        .ok_or("a tools/list result without a tools array")?
        .clone();
    let next = match result.get("nextCursor") {
        None | Some(Value::Null) => None,
        Some(Value::String(cursor)) => Some(cursor.clone()),
        Some(_) => return Err("a nextCursor that isn't a string".to_owned()),
    };
    Ok((tools, next))
}

/// One tool from a `tools/list` page, held to [`check_tool`].
///
/// The parser's reason for a tool that doesn't fit MCP's shape names only the field, so the
/// reason names the tool too when it has a name.
pub(super) fn parse_tool(value: Value) -> Result<Tool, String> {
    let name = value.get("name").and_then(Value::as_str);
    let name = name.map(|name| cap_chars(name.to_owned(), NAME_SHOWN).0);
    let tool: Tool = serde_json::from_value(value).map_err(|e| match name {
        Some(name) => format!("{name} is described in a way Synevyr can't read: {e}"),
        None => e.to_string(),
    })?;
    let (title, description) = (tool.title.as_deref(), tool.description.as_deref());
    check_tool(&tool.name, title, description, &tool.input_schema)?;
    Ok(tool)
}

/// Checks a tool before Synevyr offers it, whether a server lists it now or the store kept it
/// from an earlier list. A name holding a character that hides or reorders text on screen, or
/// a format or default ignorable character such as a zero-width space or a Hangul filler, is
/// refused, since people read the name where they choose and approve the tool's calls, and
/// could read another name than the one called. So is an input schema that isn't an object.
/// A tag character anywhere in its title, description or input schema is refused too: it
/// draws as nothing while a model reads it, so it can carry instructions no person sees. Bidi
/// and control characters in that text stay, since people see them escaped.
///
/// # Errors
///
/// Fails with why the tool is left out, naming the character by its code point and the tool
/// by the first [`NAME_SHOWN`] characters of its name.
pub fn check_tool(
    name: &str,
    title: Option<&str>,
    description: Option<&str>,
    input_schema: &Value,
) -> Result<(), String> {
    let shown = cap_chars(name.to_owned(), NAME_SHOWN).0;
    if let Some(c) = name.chars().find(|&c| hidden(c).is_some() || is_format_or_ignorable(c)) {
        return Err(format!(
            "{shown}'s name holds {}, a character that hides or reorders text on screen",
            code_point(c)
        ));
    }
    if !input_schema.is_object() {
        return Err(format!("{shown}'s inputSchema isn't a JSON object"));
    }
    if let Some((field, c)) = tagged(title, description, input_schema) {
        return Err(format!(
            "{shown}'s {field} holds {}, a tag character, which draws as nothing while a model \
             reads it",
            code_point(c)
        ));
    }
    Ok(())
}

/// Logs that `server` offered a tool Synevyr left out, and why. The caller blanks the server's
/// secrets out of `reason` first, or passes text the store kept blanked.
pub fn log_left_out(server: &str, reason: &str) {
    tracing::warn!(server = %server, "left out a tool: {reason}");
}

/// `c` as people look it up, such as `U+200B`.
fn code_point(c: char) -> String {
    format!("U+{:04X}", u32::from(c))
}

/// The first field of a tool's text that holds a tag character, and the character.
fn tagged(
    title: Option<&str>,
    description: Option<&str>,
    input_schema: &Value,
) -> Option<(&'static str, char)> {
    [("title", title), ("description", description)]
        .into_iter()
        .find_map(|(field, text)| Some((field, tag_in(text?)?)))
        .or_else(|| Some(("inputSchema", tag_in_json(input_schema)?)))
}

/// The first tag character in `text`.
fn tag_in(text: &str) -> Option<char> {
    text.chars().find(|&c| hidden(c) == Some(Hidden::Tag))
}

/// The first tag character in any string or field name inside `value`. The parser stops
/// nesting at 128 levels, which bounds the depth this walks.
fn tag_in_json(value: &Value) -> Option<char> {
    match value {
        Value::String(text) => tag_in(text),
        Value::Array(items) => items.iter().find_map(tag_in_json),
        Value::Object(fields) => {
            fields.iter().find_map(|(name, item)| tag_in(name).or_else(|| tag_in_json(item)))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => None,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireResult {
    #[serde(default)]
    content: Vec<Value>,
    #[serde(default)]
    is_error: bool,
    #[serde(default)]
    structured_content: Option<Value>,
}

/// The result of `tools/call`.
pub(super) fn parse_result(result: Value) -> Result<ToolResult, String> {
    let wire: WireResult = serde_json::from_value(result).map_err(|e| e.to_string())?;
    Ok(ToolResult {
        content: wire.content.iter().map(content).collect(),
        is_error: wire.is_error,
        structured: wire.structured_content,
    })
}

fn content(item: &Value) -> Content {
    let text = |key: &str| item.get(key).and_then(Value::as_str);
    let kind = text("type").unwrap_or("unknown");
    if kind == "text"
        && let Some(body) = text("text")
    {
        return Content::Text(body.to_owned());
    }
    let resource = item.get("resource").unwrap_or(item);
    let field = |key: &str| resource.get(key).and_then(Value::as_str);
    let bytes = match (field("data").or(field("blob")), field("text")) {
        (Some(base64), _) => decoded_len(base64),
        (None, Some(body)) => body.len(),
        (None, None) => item.get("size").and_then(Value::as_u64).map_or_else(
            || item.to_string().len(),
            |size| usize::try_from(size).unwrap_or(usize::MAX),
        ),
    };
    Content::Described {
        kind: kind.to_owned(),
        mime_type: field("mimeType").map(str::to_owned),
        bytes,
        uri: field("uri").map(str::to_owned),
    }
}

/// The number of bytes `base64` decodes to, worked out from its length so a large image is
/// never decoded just to be measured.
fn decoded_len(base64: &str) -> usize {
    let symbols = base64.bytes().filter(|b| !b.is_ascii_whitespace()).count();
    let padding = base64.trim_end().bytes().rev().take_while(|&b| b == b'=').count();
    let tail = match symbols % 4 {
        2 => 1,
        3 => 2,
        _ => 0,
    };
    (symbols / 4 * 3 + tail).saturating_sub(padding)
}
