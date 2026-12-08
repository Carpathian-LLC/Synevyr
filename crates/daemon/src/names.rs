//! Provider and integration names: short, lowercase, and free of `/` and `.`, so
//! `provider/model` and `<integration>.<tool>` always split one way.

#[cfg(test)]
mod tests;

/// The longest provider or integration name accepted.
const MAX_LEN: usize = 32;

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
