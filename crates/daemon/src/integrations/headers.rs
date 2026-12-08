//! The HTTP headers a remote MCP server reads alongside the body: tool parameters a tool marks
//! with `x-mcp-header`, and how any value is made safe to carry in a header.

#[cfg(test)]
mod tests;

use std::collections::HashSet;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

/// The schema keyword that marks a parameter to mirror into a header.
const MARK: &str = "x-mcp-header";

/// What starts and ends a value sent as base64.
const SENTINEL: (&str, &str) = ("=?base64?", "?=");

/// The only JSON Schema types a marked parameter may have.
const HEADER_TYPES: [&str; 3] = ["string", "integer", "boolean"];

/// One parameter a tool mirrors into a header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ParamHeader {
    /// The full header name, such as `Mcp-Param-Region`.
    pub name: String,
    /// The chain of property names that leads to the parameter in the arguments.
    pub path: Vec<String>,
}

/// The headers `schema` asks for, or why the tool must be refused: a mark that is malformed,
/// repeated, on the wrong type, or somewhere other than a chain of `properties`.
pub(super) fn param_headers(schema: &Value) -> Result<Vec<ParamHeader>, String> {
    let mut found = Vec::new();
    collect_marked(schema, &mut Vec::new(), &mut found)?;
    if count_marks(schema) != found.len() {
        return Err(format!("an {MARK} sits outside a chain of properties"));
    }
    let mut seen = HashSet::new();
    for header in &found {
        if !seen.insert(header.name.to_ascii_lowercase()) {
            return Err(format!("{} is marked twice", header.name));
        }
    }
    Ok(found)
}

fn collect_marked(
    schema: &Value,
    path: &mut Vec<String>,
    found: &mut Vec<ParamHeader>,
) -> Result<(), String> {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Ok(());
    };
    for (key, property) in properties {
        path.push(key.clone());
        if let Some(mark) = property.get(MARK).filter(|mark| !mark.is_object()) {
            found.push(marked(mark, property, path)?);
        }
        collect_marked(property, path, found)?;
        path.pop();
    }
    Ok(())
}

fn marked(mark: &Value, property: &Value, path: &[String]) -> Result<ParamHeader, String> {
    let parameter = path.join(".");
    let name = mark
        .as_str()
        .filter(|name| is_token(name))
        .ok_or_else(|| format!("{parameter} has an {MARK} that isn't a valid header name"))?;
    let kind = property.get("type").and_then(Value::as_str).unwrap_or("untyped");
    if !HEADER_TYPES.contains(&kind) {
        return Err(format!(
            "{parameter} is {kind}, and only strings, integers and booleans can be headers"
        ));
    }
    Ok(ParamHeader { name: format!("Mcp-Param-{name}"), path: path.to_vec() })
}

/// Every mark anywhere in `value`, reachable or not. A property that happens to be named
/// `x-mcp-header` holds a schema object, so it isn't counted.
fn count_marks(value: &Value) -> usize {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, inner)| usize::from(key == MARK && !inner.is_object()) + count_marks(inner))
            .sum(),
        Value::Array(items) => items.iter().map(count_marks).sum(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
    }
}

/// An HTTP field name: one or more `tchar` (RFC 9110 section 5.6.2).
fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// The header for each marked parameter present in `arguments`. A parameter that is absent,
/// null, or not a string, number or boolean sends no header.
pub(super) fn param_values(headers: &[ParamHeader], arguments: &Value) -> Vec<(String, String)> {
    headers
        .iter()
        .filter_map(|header| {
            let value = header.path.iter().try_fold(arguments, |inner, key| inner.get(key))?;
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                Value::Bool(flag) => flag.to_string(),
                Value::Null | Value::Array(_) | Value::Object(_) => return None,
            };
            Some((header.name.clone(), header_value(&text)))
        })
        .collect()
}

/// `value` as a header carries it: as-is when it's plain ASCII with no whitespace at either
/// end, otherwise base64 between the `=?base64?` and `?=` markers. A plain value that already
/// looks like the markers is encoded too, so the server never decodes it by mistake.
pub(super) fn header_value(value: &str) -> String {
    let (start, end) = SENTINEL;
    let printable = value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b));
    let trimmed = value.trim_matches([' ', '\t']) == value;
    let marked = value.starts_with(start) && value.ends_with(end);
    if printable && trimmed && !marked {
        return value.to_owned();
    }
    format!("{start}{}{end}", STANDARD.encode(value))
}
