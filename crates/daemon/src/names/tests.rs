use super::is_valid;

#[test]
fn is_valid_accepts_lowercase_names_with_digits_and_dashes() {
    for name in ["openai", "lm-studio", "a", "work2"] {
        assert!(is_valid(name), "{name}");
    }
}

#[test]
fn is_valid_refuses_slashes_spaces_capitals_and_leading_digits() {
    for name in ["", "a/b", "my provider", "OpenAI", "2nd", "-x", "ünï"] {
        assert!(!is_valid(name), "{name}");
    }
}

#[test]
fn is_valid_refuses_names_over_32_characters() {
    assert!(is_valid(&"a".repeat(32)));
    assert!(!is_valid(&"a".repeat(33)));
}
