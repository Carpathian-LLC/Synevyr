//! Cutting text to a number of characters. The cut counts characters, not bytes, so it never
//! splits one.

#[cfg(test)]
mod tests;

/// `text` cut to `limit` characters, and whether it was cut.
#[must_use]
pub fn cap_chars(mut text: String, limit: usize) -> (String, bool) {
    match text.char_indices().nth(limit) {
        Some((end, _)) => {
            text.truncate(end);
            (text, true)
        }
        None => (text, false),
    }
}
