//! Finding and replacing by regular expression. The regex crate matches in time linear in the
//! text, so no pattern can stall the daemon, and a compiled pattern is held to
//! [`MAX_COMPILED_BYTES`].

use regex::{Captures, Regex, RegexBuilder};
use serde_json::{Map, Value, json};

/// The most characters a pattern may hold: room for any pattern a person writes by hand.
pub(super) const MAX_PATTERN_CHARS: usize = 1_000;

/// The most matches `text.regex_find` returns: more than a model reads one by one, while the
/// list stays well inside what a tool may return.
pub(super) const MAX_MATCHES: usize = 1_000;

/// The most memory one compiled pattern may take, in bytes: far past what a hand-written
/// pattern needs, while a pattern such as `\w{1000}{1000}` is refused rather than built.
const MAX_COMPILED_BYTES: usize = 1 << 20;

/// Every match of `pattern` in `text`, at most [`MAX_MATCHES`], each with where it starts in
/// characters, its numbered groups and its named ones.
pub(super) fn find(pattern: &str, text: &str) -> Result<Value, String> {
    let regex = compiled(pattern)?;
    let names: Vec<Option<&str>> = regex.capture_names().collect();
    let mut found = Vec::new();
    let (mut bytes_seen, mut chars_seen) = (0, 0);
    let mut every = regex.captures_iter(text);
    for captures in every.by_ref().take(MAX_MATCHES) {
        let Some(whole) = captures.get(0) else { continue };
        let skipped = text.get(bytes_seen..whole.start()).unwrap_or_default();
        chars_seen = skipped.chars().count().saturating_add(chars_seen);
        bytes_seen = whole.start();
        found.push(matched(&captures, &names, chars_seen));
    }
    let more = every.next().is_some();
    Ok(json!({ "count": found.len(), "matches": found, "more": more }))
}

/// `pattern`'s every match in `text` replaced by `replacement`, where `$1` or `$name` puts a
/// group in, with how many it replaced.
pub(super) fn replace(pattern: &str, text: &str, replacement: &str) -> Result<Value, String> {
    let regex = compiled(pattern)?;
    let replaced = regex.find_iter(text).count();
    let changed = regex.replace_all(text, replacement);
    Ok(json!({ "text": changed, "replaced": replaced }))
}

/// `pattern` compiled, or why it can't be.
fn compiled(pattern: &str) -> Result<Regex, String> {
    let length = pattern.chars().count();
    if length > MAX_PATTERN_CHARS {
        return Err(format!(
            "The pattern is {length} characters, past the {MAX_PATTERN_CHARS} a pattern may hold."
        ));
    }
    RegexBuilder::new(pattern)
        .size_limit(MAX_COMPILED_BYTES)
        .dfa_size_limit(MAX_COMPILED_BYTES)
        .build()
        .map_err(|e| format!("The pattern can't be used: {e}"))
}

/// One match as `text.regex_find` returns it, starting `start` characters in.
fn matched(captures: &Captures<'_>, names: &[Option<&str>], start: usize) -> Value {
    let text = |index: usize| captures.get(index).map(|group| group.as_str());
    let groups: Vec<Option<&str>> = (1..captures.len()).map(text).collect();
    let mut by_name = Map::new();
    for (index, name) in names.iter().enumerate() {
        if let Some(name) = name {
            by_name.insert((*name).to_owned(), json!(text(index)));
        }
    }
    json!({ "start": start, "text": text(0), "groups": groups, "named": by_name })
}
