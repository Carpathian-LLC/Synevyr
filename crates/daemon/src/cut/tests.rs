use super::cap_chars;

#[test]
fn cap_chars_text_at_the_limit_is_kept_whole() {
    assert_eq!(cap_chars("abc".to_owned(), 3), ("abc".to_owned(), false));
}

#[test]
fn cap_chars_text_past_the_limit_keeps_that_many_characters_not_bytes() {
    assert_eq!(cap_chars("añb".to_owned(), 2), ("añ".to_owned(), true));
}

#[test]
fn cap_chars_at_zero_keeps_nothing_and_says_it_cut_only_text_there_was() {
    assert_eq!(cap_chars("ñ".to_owned(), 0), (String::new(), true));
    assert_eq!(cap_chars(String::new(), 0), (String::new(), false));
}
