use super::{Capture, Printed};

#[test]
fn keep_under_the_cap_keeps_every_byte() {
    let capture = Capture::new(16);
    capture.keep(b"hello ");
    capture.keep(b"there");
    assert_eq!(capture.printed(), Printed { bytes: b"hello there".to_vec(), truncated: false });
}

#[test]
fn keep_past_the_cap_keeps_the_first_bytes_and_marks_the_rest_dropped() {
    let capture = Capture::new(8);
    capture.keep(b"hello ");
    capture.keep(b"there");
    capture.keep(b"and more");
    assert_eq!(capture.printed(), Printed { bytes: b"hello th".to_vec(), truncated: true });
}

#[test]
fn keep_exactly_the_cap_is_not_truncated() {
    let capture = Capture::new(5);
    capture.keep(b"hello");
    capture.keep(b"");
    assert!(!capture.printed().truncated);
}

#[test]
fn keep_shared_between_clones_lands_in_one_place() {
    let capture = Capture::new(16);
    capture.clone().keep(b"one ");
    capture.keep(b"two");
    assert_eq!(capture.printed().text(), "one two");
}

#[test]
fn text_of_a_character_cut_in_half_shows_the_replacement_character() {
    let capture = Capture::new(4);
    capture.keep("abcé".as_bytes());
    assert_eq!(capture.printed().text(), "abc\u{fffd}");
}
