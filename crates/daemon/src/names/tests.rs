use super::{is_valid, named, replaced, trimmed};

#[test]
fn named_trims_a_name() {
    assert_eq!(named("  Port testing ", "The playbook").unwrap(), "Port testing");
}

#[test]
fn named_refuses_a_blank_name() {
    assert!(named("  ", "The playbook").unwrap_err().contains("needs a name"));
}

#[test]
fn named_refuses_a_line_break_hidden_text_or_a_long_name() {
    for name in ["a\nb".to_owned(), "Tab\there".to_owned(), "x\u{202e}".to_owned(), "x".repeat(65)]
    {
        assert!(named(&name, "The playbook").is_err(), "{name:?}");
    }
    assert!(named(&"x".repeat(64), "The playbook").is_ok());
}

#[test]
fn named_refused_name_is_not_repeated_in_the_reason() {
    for name in ["Contract\nreview".to_owned(), "Contract review ".repeat(5)] {
        let why = named(&name, "The playbook").unwrap_err();
        assert!(!why.contains(name.trim()), "{why}");
    }
}

#[test]
fn trimmed_blank_means_none() {
    assert_eq!(trimmed(Some("   ".into())), None);
    assert_eq!(trimmed(Some(" openai/gpt-5 ".into())).as_deref(), Some("openai/gpt-5"));
}

#[test]
fn replaced_is_trimmed_and_never_held_to_the_rules_for_a_new_name() {
    let long = "x".repeat(80);
    for saved in ["draft\u{202e}", "two\nlines", long.as_str()] {
        let found = replaced(Some(format!(" {saved} ")), "The playbook").unwrap();
        assert_eq!(found.as_deref(), Some(saved));
    }
    assert_eq!(replaced(None, "The playbook").unwrap(), None);
}

#[test]
fn replaced_blank_points_at_replaces() {
    let refused = replaced(Some("  ".into()), "The playbook being edited").unwrap_err();
    assert_eq!(refused.field(), Some("/replaces"));
    assert!(refused.message.contains("needs a name"), "{refused}");
}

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
