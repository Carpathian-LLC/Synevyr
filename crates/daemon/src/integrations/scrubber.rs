//! Blanking a server's secrets out of everything it says: its URL, its key and its
//! environment values. The engine blanks before it cuts a text short and before a log line
//! repeats it, since a cut through a secret leaves a start that no blanking finds.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use reqwest::Url;
use serde_json::Value;

use super::McpServer;
use crate::secrets::{KEY_BLANKED, Secret, blank_value};

/// What a URL that can't be parsed reads as.
const URL_BLANKED: &str = "[URL]";
/// What a URL's user name reads as.
const USER_BLANKED: &str = "[URL user]";
/// What a URL's password reads as.
const PASSWORD_BLANKED: &str = "[URL password]";
/// What a URL's path reads as, since a server may take its token there.
const PATH_BLANKED: &str = "[URL path]";
/// What a URL's query, and each value in it, reads as.
const QUERY_BLANKED: &str = "[URL query]";

/// Blanks a server's secrets out of text: the URL becomes its host, and each part of it that
/// can hold a token, the key and each environment value become a label that names it.
pub struct Scrubber {
    /// Each secret and what it reads as, longest secret first, so one that holds another is
    /// blanked whole.
    blanks: Vec<(Secret, String)>,
}

impl Scrubber {
    /// A scrubber for `server`'s secrets. Each one is blanked as [`Secret::blank`] blanks a
    /// provider's key, so one too short to be a secret stays.
    #[must_use]
    pub fn new(server: &McpServer) -> Self {
        let mut blanks: Vec<(Secret, String)> = Vec::new();
        match server {
            McpServer::Local { env, .. } => {
                for (variable, value) in env {
                    blanks.push((Secret::new(value.clone()), format!("[{variable}]")));
                }
            }
            McpServer::Remote { url, bearer } => {
                let parts = url_blanks(url).into_iter();
                blanks.extend(parts.map(|(part, blank)| (Secret::new(part), blank)));
                blanks.extend(bearer.iter().map(|key| (key.clone(), KEY_BLANKED.to_owned())));
            }
        }
        blanks.sort_by_key(|(secret, _)| Reverse(secret.expose().len()));
        Self { blanks }
    }

    /// `text` with every secret blanked out.
    #[must_use]
    pub fn scrub(&self, text: &str) -> String {
        self.blanks.iter().fold(text.to_owned(), |text, (secret, blank)| secret.blank(&text, blank))
    }

    /// `value` with every secret blanked out of each string and field name in it.
    #[must_use]
    pub fn scrub_value(&self, value: Value) -> Value {
        blank_value(value, &|text| self.scrub(text))
    }

    /// The start of `text`, words a server sent, safe to show: every secret blanked out, then
    /// cut to a readable length as [`Secret::excerpt`] cuts.
    #[must_use]
    pub fn excerpt(&self, text: &str) -> String {
        Secret::excerpt(&self.scrub(text), None)
    }

    /// `text`, the start of a longer text cut off at its end, with every secret blanked out.
    /// A cut through a secret leaves its start, which no blanking finds, so an ending that
    /// starts a secret is dropped first.
    #[must_use]
    pub fn scrub_start(&self, text: &str) -> String {
        let dropped =
            self.blanks.iter().map(|(secret, _)| partial_ending(text, secret.expose())).max();
        let kept = text.len().saturating_sub(dropped.unwrap_or_default());
        self.scrub(text.get(..kept).unwrap_or_default())
    }
}

/// How many bytes at the end of `text` are the start of `secret`, and not all of it.
fn partial_ending(text: &str, secret: &str) -> usize {
    text.char_indices()
        .filter_map(|(at, _)| text.get(at..))
        .find(|ending| ending.len() < secret.len() && secret.starts_with(ending))
        .map_or(0, str::len)
}

/// The parts of `url` that can hold a token, each with what it reads as.
fn url_blanks(url: &str) -> Vec<(String, String)> {
    let Ok(parsed) = Url::parse(url.trim()) else {
        return vec![(url.to_owned(), URL_BLANKED.to_owned())];
    };
    let host = parsed.host_str().unwrap_or(URL_BLANKED).to_owned();
    let mut blanks = vec![
        (url.to_owned(), host.clone()),
        (parsed.as_str().to_owned(), host),
        (parsed.username().to_owned(), USER_BLANKED.to_owned()),
        (parsed.path().to_owned(), PATH_BLANKED.to_owned()),
    ];
    blanks.extend(parsed.password().map(|password| (password.to_owned(), PASSWORD_BLANKED.into())));
    blanks.extend(parsed.query().map(|query| (query.to_owned(), QUERY_BLANKED.to_owned())));
    blanks
        .extend(parsed.query_pairs().map(|(_, value)| (value.into_owned(), QUERY_BLANKED.into())));
    blanks
}
