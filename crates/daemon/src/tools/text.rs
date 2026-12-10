//! The text tools: comparing two texts, finding and replacing by pattern, counting words and
//! reading level, hashing, and encoding. Each works only on the text it's given, so each is
//! G0, and each holds its input to [`MAX_INPUT_CHARS`].

mod codec;
mod diff;
mod pattern;
mod stats;
#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::{Value, json};
use synevyr_protocol::methods::Grade;

use super::builtin::{Builtin, MAX_OUTPUT_CHARS, arguments_of, string as text};

/// The most characters a text tool reads from any one input: as much as one tool's output
/// holds, so a model can work on whatever another tool gave it.
pub(super) const MAX_INPUT_CHARS: usize = MAX_OUTPUT_CHARS;

/// A text tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTool {
    /// `text.decode`.
    Decode,
    /// `text.diff`.
    Diff,
    /// `text.encode`.
    Encode,
    /// `text.hash`.
    Hash,
    /// `text.regex_find`.
    RegexFind,
    /// `text.regex_replace`.
    RegexReplace,
    /// `text.stats`.
    Stats,
}

impl TextTool {
    /// Every text tool, by name.
    pub(super) const ALL: [Self; 7] = [
        Self::Decode,
        Self::Diff,
        Self::Encode,
        Self::Hash,
        Self::RegexFind,
        Self::RegexReplace,
        Self::Stats,
    ];

    /// The name clients and the protocol use.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Decode => "text.decode",
            Self::Diff => "text.diff",
            Self::Encode => "text.encode",
            Self::Hash => "text.hash",
            Self::RegexFind => "text.regex_find",
            Self::RegexReplace => "text.regex_replace",
            Self::Stats => "text.stats",
        }
    }

    /// Each only reads the text it's given and returns a result, so each is G0.
    pub(super) const fn floor(self) -> Grade {
        Grade::G0
    }

    /// What it does, in the words a model reads.
    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::Decode => {
                "Turns base64, base64url, URL-encoded or hex text back into the text it came \
                 from. Fails when the result isn't UTF-8 text."
            }
            Self::Diff => {
                "Compares two texts line by line and shows what was removed (-) and added (+), \
                 with a few unchanged lines around each change."
            }
            Self::Encode => "Encodes text as base64, base64url, URL-encoded text or hex.",
            Self::Hash => "Works out the SHA-256, SHA-384 or SHA-512 hash of text, in hex.",
            Self::RegexFind => {
                "Finds every match of a regular expression in text, with where each starts and \
                 its numbered and named groups. Uses Rust regex syntax, which has no \
                 look-around or back-references."
            }
            Self::RegexReplace => {
                "Replaces every match of a regular expression in text and returns the new text \
                 and how many matches it replaced. Write $1 or $name in the replacement for a \
                 group."
            }
            Self::Stats => {
                "Counts a text's characters, words, sentences and paragraphs, and gives its \
                 reading time and Flesch reading ease, where a higher score reads more easily."
            }
        }
    }

    /// Its properties, and the ones it requires.
    pub(super) fn schema(self) -> (Value, Value) {
        match self {
            Self::Decode | Self::Encode => {
                let formats = json!({ "type": "string", "enum": codec::FORMATS });
                (json!({ "text": text("The text."), "format": formats }), json!(["text", "format"]))
            }
            Self::Diff => (
                json!({ "before": text("The older text."), "after": text("The newer text.") }),
                json!(["before", "after"]),
            ),
            Self::Hash => {
                let algorithms = json!({ "type": "string", "enum": codec::ALGORITHMS });
                (json!({ "text": text("The text."), "algorithm": algorithms }), json!(["text"]))
            }
            Self::RegexFind => (
                json!({ "pattern": pattern_property(), "text": text("The text to search.") }),
                json!(["pattern", "text"]),
            ),
            Self::RegexReplace => (
                json!({
                    "pattern": pattern_property(),
                    "text": text("The text to change."),
                    "replacement": text("What each match becomes. $1 or $name puts a group in.")
                }),
                json!(["pattern", "text", "replacement"]),
            ),
            Self::Stats => (json!({ "text": text("The text.") }), json!(["text"])),
        }
    }

    /// Runs a call with `arguments`.
    pub(super) fn run(self, arguments: &Value) -> Result<String, String> {
        let tool = Builtin::Text(self);
        let answer = match self {
            Self::Decode => {
                let Coded { text, format } = arguments_of(tool, arguments)?;
                codec::decode(&bounded(text)?, &format)?
            }
            Self::Diff => {
                let Compared { before, after } = arguments_of(tool, arguments)?;
                diff::diff(&bounded(before)?, &bounded(after)?)?
            }
            Self::Encode => {
                let Coded { text, format } = arguments_of(tool, arguments)?;
                codec::encode(&bounded(text)?, &format)?
            }
            Self::Hash => {
                let Hashed { text, algorithm } = arguments_of(tool, arguments)?;
                codec::hash(&bounded(text)?, algorithm.as_deref())?
            }
            Self::RegexFind => {
                let Found { pattern, text } = arguments_of(tool, arguments)?;
                pattern::find(&pattern, &bounded(text)?)?
            }
            Self::RegexReplace => {
                let Replaced { pattern, text, replacement } = arguments_of(tool, arguments)?;
                pattern::replace(&pattern, &bounded(text)?, &bounded(replacement)?)?
            }
            Self::Stats => {
                let Plain { text } = arguments_of(tool, arguments)?;
                stats::stats(&bounded(text)?)
            }
        };
        fitting(answer.to_string())
    }
}

/// `output`, or why it's too long for a tool to return, such as the hex of a long text.
fn fitting(output: String) -> Result<String, String> {
    let length = output.chars().count();
    if length > MAX_OUTPUT_CHARS {
        return Err(format!(
            "The result is {length} characters, past the {MAX_OUTPUT_CHARS} a tool returns. \
             Call again with a shorter text."
        ));
    }
    Ok(output)
}

/// The `pattern` property of the regex tools.
fn pattern_property() -> Value {
    json!({
        "type": "string",
        "maxLength": pattern::MAX_PATTERN_CHARS,
        "description": "A regular expression, such as (?i)error \\d+. (?i) ignores case."
    })
}

/// `text`, or why it's too long for a text tool.
pub(super) fn bounded(text: String) -> Result<String, String> {
    let length = text.chars().count();
    if length > MAX_INPUT_CHARS {
        return Err(format!(
            "The text is {length} characters, past the {MAX_INPUT_CHARS} a text tool reads. \
             Split it and call again for each part."
        ));
    }
    Ok(text)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plain {
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Coded {
    text: String,
    format: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hashed {
    text: String,
    algorithm: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Compared {
    before: String,
    after: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Found {
    pattern: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replaced {
    pattern: String,
    text: String,
    replacement: String,
}
