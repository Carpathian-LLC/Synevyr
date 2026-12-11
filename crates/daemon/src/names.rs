//! Names. Provider and integration names are short, lowercase, and free of `/` and `.`, so
//! `provider/model` and `<integration>.<tool>` always split one way. Names people give
//! playbooks, Plays, skills and workspaces are one line of plain text.

#[cfg(test)]
mod tests;

use synevyr_protocol::RpcError;
use synevyr_protocol::hidden::hidden;

/// The longest provider or integration name accepted.
const MAX_LEN: usize = 32;
/// The longest name a person can give a playbook, Play, skill or workspace.
const MAX_NAME: usize = 64;

/// Whether `name` can name a provider or an integration: 1 to 32 characters of `a-z`, `0-9`
/// and `-`, starting with a letter.
#[must_use]
pub fn is_valid(name: &str) -> bool {
    let mut chars = name.chars();
    let starts_with_letter = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    starts_with_letter
        && name.len() <= MAX_LEN
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `value` trimmed, or `None` when it's blank.
pub(crate) fn trimmed(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// `replaces` trimmed, as the name it looks up was when it was saved, or an error at
/// `/replaces` when it's blank. It's never held to the other rules of [`named`]: it can only
/// find a name already saved, so a name saved under older rules can still be edited and
/// renamed. `what` says what it names, such as "The playbook being edited".
pub(crate) fn replaced(replaces: Option<String>, what: &str) -> Result<Option<String>, RpcError> {
    let Some(old) = replaces else {
        return Ok(None);
    };
    let old = old.trim();
    if old.is_empty() {
        return Err(RpcError::invalid_field("/replaces", format!("{what} needs a name.")));
    }
    Ok(Some(old.to_owned()))
}

/// `name` trimmed, when it is 1 to 64 characters with no character that hides text on screen,
/// such as a line break or a bidi override. The reason for a name that isn't never repeats it,
/// since the name is what's wrong.
pub(crate) fn named(name: &str, what: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("{what} needs a name."));
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("The name is longer than {MAX_NAME} characters."));
    }
    if name.chars().any(|c| hidden(c).is_some()) {
        let why = "The name has a line break, tab or other hidden character. Use one line of text.";
        return Err(why.to_owned());
    }
    Ok(name.to_owned())
}
