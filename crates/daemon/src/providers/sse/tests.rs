use synevyr_protocol::message::MAX_LINE;

use super::{Event, Parser};

fn event(name: Option<&str>, data: &str) -> Event {
    Event { name: name.map(str::to_owned), data: data.to_owned() }
}

#[test]
fn feed_whole_events_yields_each() {
    let mut parser = Parser::default();
    let events = parser.feed(b"data: one\n\ndata: two\n\n").unwrap();
    assert_eq!(events, [event(None, "one"), event(None, "two")]);
}

#[test]
fn feed_line_that_never_ends_is_refused_once_past_the_limit() {
    let mut parser = Parser::default();
    let chunk = vec![b'x'; MAX_LINE / 2 + 1];
    assert!(parser.feed(&chunk).is_ok());
    assert!(parser.feed(&chunk).is_err());
}

#[test]
fn feed_event_whose_data_lines_add_up_past_the_limit_is_refused() {
    let mut parser = Parser::default();
    let line = format!("data: {}\n", "x".repeat(MAX_LINE / 2 + 1));
    assert!(parser.feed(line.as_bytes()).is_ok());
    assert!(parser.feed(line.as_bytes()).is_err());
}

#[test]
fn feed_event_split_across_chunks_yields_it_once_complete() {
    let mut parser = Parser::default();
    assert_eq!(parser.feed(b"event: delta\nda").unwrap(), []);
    assert_eq!(parser.feed(b"ta: {\"a\":1}\n").unwrap(), []);
    assert_eq!(parser.feed(b"\n").unwrap(), [event(Some("delta"), "{\"a\":1}")]);
}

#[test]
fn feed_crlf_line_endings_and_comments_are_handled() {
    let mut parser = Parser::default();
    let events = parser.feed(b": keep-alive\r\n\r\ndata: x\r\n\r\n").unwrap();
    assert_eq!(events, [event(None, "x")]);
}

#[test]
fn feed_multiple_data_lines_join_with_newlines() {
    let mut parser = Parser::default();
    assert_eq!(parser.feed(b"data: a\ndata: b\n\n").unwrap(), [event(None, "a\nb")]);
}

#[test]
fn feed_name_does_not_leak_into_the_next_event() {
    let mut parser = Parser::default();
    let events = parser.feed(b"event: ping\n\ndata: x\n\n").unwrap();
    assert_eq!(events, [event(None, "x")]);
}

#[test]
fn feed_multibyte_character_split_across_chunks_survives() {
    let mut parser = Parser::default();
    let bytes = "data: é\n\n".as_bytes();
    assert_eq!(parser.feed(&bytes[..7]).unwrap(), []);
    assert_eq!(parser.feed(&bytes[7..]).unwrap(), [event(None, "é")]);
}
