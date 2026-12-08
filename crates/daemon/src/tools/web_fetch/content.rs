//! What a response body holds and how to read it: HTML becomes text, text formats pass
//! through, and anything else, such as an image or a PDF, is described instead of read. Text
//! is decoded from the character set the response declares.

#[cfg(test)]
mod tests;

use encoding_rs::{Encoding, UTF_8};
use reqwest::Url;

use super::html::{self, Page};
use super::stop::Stop;

/// How far into a page to look for a `<meta>` charset, the window the HTML standard's prescan
/// uses.
const META_SCAN_BYTES: usize = 1024;
/// Media types that are HTML.
const HTML_TYPES: &[&str] = &["text/html", "application/xhtml+xml"];
/// Media types outside `text/` that are text a model can read.
const TEXT_TYPES: &[&str] = &[
    "application/json",
    "application/xml",
    "application/javascript",
    "application/x-ndjson",
    "application/yaml",
    "application/x-yaml",
    "application/toml",
];
/// Structured-syntax suffixes (RFC 6839) of text types, such as `application/ld+json`.
const TEXT_SUFFIXES: &[&str] = &["+json", "+xml", "+yaml"];

enum Kind {
    Html,
    Text,
    Other,
}

/// The title and text of `body`, sent from `url` as `content_type`, or `None` when the body
/// isn't text. Reading HTML ends at `stop`, and writing its text soon after `max_chars`.
pub(super) fn read_body(
    body: &[u8],
    content_type: Option<&str>,
    url: &Url,
    stop: &Stop,
    max_chars: usize,
) -> Option<Page> {
    let content_type = content_type.filter(|t| !t.trim().is_empty());
    match classify_body(content_type, body) {
        Kind::Html => {
            let encoding = declared_charset(content_type).or_else(|| meta_charset(body));
            Some(html::read_html(&decode_text(body, encoding), url, stop, max_chars))
        }
        Kind::Text => {
            let text = decode_text(body, declared_charset(content_type));
            Some(Page { title: None, text, is_partial: false })
        }
        Kind::Other => None,
    }
}

/// Says what a body that isn't text was, so a model knows why there's nothing to read.
pub(super) fn describe(content_type: Option<&str>, bytes: usize, is_partial: bool) -> String {
    let kind = content_type
        .map(essence)
        .filter(|essence| !essence.is_empty())
        .unwrap_or_else(|| "content of an unknown type".to_owned());
    let size =
        if is_partial { format!("more than {bytes} bytes") } else { format!("{bytes} bytes") };
    format!(
        "{kind}, {size}. This isn't text, so there's nothing to read. Synevyr reads web pages \
         and text formats such as JSON, XML, CSV and markdown"
    )
}

fn classify_body(content_type: Option<&str>, body: &[u8]) -> Kind {
    let Some(essence) = content_type.map(essence) else {
        return sniff(body);
    };
    if HTML_TYPES.contains(&essence.as_str()) {
        Kind::Html
    } else if essence.starts_with("text/")
        || TEXT_TYPES.contains(&essence.as_str())
        || TEXT_SUFFIXES.iter().any(|suffix| essence.ends_with(suffix))
    {
        Kind::Text
    } else {
        Kind::Other
    }
}

/// The media type without its parameters, lowercased: `text/html` from
/// `Text/HTML; charset=utf-8`.
fn essence(content_type: &str) -> String {
    content_type.split(';').next().unwrap_or_default().trim().to_ascii_lowercase()
}

/// What a body sent without a `Content-Type` holds: HTML when it opens like a page, text when
/// it decodes as UTF-8 without NUL bytes, anything else otherwise.
fn sniff(body: &[u8]) -> Kind {
    let opening: Vec<u8> = body
        .iter()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(b"<!doctype html".len())
        .map(u8::to_ascii_lowercase)
        .collect();
    if opening.starts_with(b"<!doctype html") || opening.starts_with(b"<html") {
        return Kind::Html;
    }
    let is_utf8 = match std::str::from_utf8(body) {
        Ok(_) => true,
        // A body cut at the byte limit can end partway through a character.
        Err(e) => e.error_len().is_none(),
    };
    if is_utf8 && !body.contains(&0) { Kind::Text } else { Kind::Other }
}

/// The encoding the `Content-Type` header's `charset` parameter names.
fn declared_charset(content_type: Option<&str>) -> Option<&'static Encoding> {
    let label = content_type?.split(';').skip(1).find_map(|parameter| {
        let (name, value) = parameter.split_once('=')?;
        name.trim().eq_ignore_ascii_case("charset").then(|| value.trim().trim_matches(['"', '\'']))
    })?;
    Encoding::for_label(label.as_bytes())
}

/// The encoding a `<meta>` tag near the top of a page declares, in either form:
/// `<meta charset="...">` or `<meta http-equiv="Content-Type" content="...; charset=...">`.
/// A UTF-16 label reads as UTF-8, as the HTML standard says, since a page whose `<meta>` reads
/// as ASCII isn't UTF-16. So does the replacement encoding, which would turn the page into a
/// single U+FFFD.
fn meta_charset(body: &[u8]) -> Option<&'static Encoding> {
    let start = body.get(..META_SCAN_BYTES).unwrap_or(body).to_ascii_lowercase();
    let start = String::from_utf8_lossy(&start);
    start.match_indices("<meta").find_map(|(at, _)| {
        let tag = start.get(at..)?.split('>').next()?;
        let (_, rest) = tag.split_once("charset")?;
        let value = rest.trim_start().strip_prefix('=')?.trim_start();
        let value = value.trim_start_matches(['"', '\'']);
        let end = value
            .find(|c: char| matches!(c, '"' | '\'' | ';' | '/') || c.is_whitespace())
            .unwrap_or(value.len());
        Encoding::for_label(value.get(..end)?.as_bytes()).map(Encoding::output_encoding)
    })
}

/// `body` as text in `encoding`, UTF-8 when none was declared. A byte order mark overrides
/// both, as browsers do, and bytes the encoding can't map become U+FFFD.
fn decode_text(body: &[u8], encoding: Option<&'static Encoding>) -> String {
    let (text, _, _) = encoding.unwrap_or(UTF_8).decode(body);
    text.into_owned()
}
