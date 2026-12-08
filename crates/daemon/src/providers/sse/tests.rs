use std::time::Duration;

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

#[test]
fn feed_whole_event_past_a_set_limit_is_refused_even_in_one_chunk() {
    let mut parser = Parser::with_limit(16);

    let refused = parser.feed(b"data: seventeen bytes!!\n\n").unwrap_err();

    assert!(refused.to_string().contains("longer than 16 bytes"), "{refused}");
    assert_eq!(Parser::with_limit(16).feed(b"data: sixteen bytes!!!\n\n").unwrap().len(), 1);
}

#[test]
fn feed_event_of_empty_data_lines_past_a_set_limit_is_refused() {
    let mut parser = Parser::with_limit(16);

    // Seventeen empty lines join into an event of sixteen newlines; eighteen pass the limit.
    assert_eq!(parser.feed("data:\n".repeat(17).as_bytes()).unwrap(), []);
    let refused = parser.feed(b"data:\n").unwrap_err();

    assert!(refused.to_string().contains("longer than 16 bytes"), "{refused}");
}

/// A chunk can hold many short lines. Each is read where it lies, so none of the chunk waits
/// in what's pending, to be moved up as each line before it leaves: work that grows with the
/// square of the chunk. A chunk of blank lines copies no byte there, which the buffer's
/// capacity counts.
#[test]
fn feed_chunk_of_blank_lines_copies_none_of_it_into_what_is_pending() {
    let mut parser = Parser::default();

    let events = parser.feed(&[b'\n'; 4096]).unwrap();

    assert_eq!(events, []);
    assert_eq!(parser.pending.capacity(), 0, "the chunk waited in what's pending");
}

/// A line can arrive a byte at a time. Each chunk is searched for a line end once and what's
/// held over never again, so a trickled line costs no more than one sent whole. Line ends
/// planted in what's held over, where `feed` never leaves one, show whether it looks there.
#[test]
fn feed_never_searches_what_it_held_over_for_a_line_end() {
    let mut parser = Parser { pending: b"data: planted\n\n".to_vec(), ..Parser::default() };

    let events = parser.feed(b"x").unwrap();

    assert_eq!(events, []);
}

#[test]
fn feed_id_and_retry_sent_with_empty_data_mark_where_to_resume() {
    let mut parser = Parser::default();

    let events = parser.feed(b"id: e1\nretry: 250\ndata:\n\n").unwrap();

    assert_eq!(events, [event(None, "")]);
    assert_eq!(parser.last_event_id(), Some("e1"));
    assert_eq!(parser.retry(), Some(Duration::from_millis(250)));
}

#[test]
fn feed_id_before_its_blank_line_is_not_yet_the_last() {
    let mut parser = Parser::default();

    parser.feed(b"id: e1\n\nid: e2\n").unwrap();

    assert_eq!(parser.last_event_id(), Some("e1"));
}

#[test]
fn feed_empty_id_or_one_holding_nul_leaves_no_id_to_resume_from() {
    let mut parser = Parser::default();
    parser.feed(b"id: e1\n\nid\n\n").unwrap();
    assert_eq!(parser.last_event_id(), None);

    let mut parser = Parser::default();
    parser.feed(b"id: a\0b\n\n").unwrap();
    assert_eq!(parser.last_event_id(), None);
}

#[test]
fn feed_retry_that_isnt_all_digits_is_ignored() {
    let mut parser = Parser::default();

    parser.feed(b"retry: 10\nretry: 1.5\nretry: -3\nretry:\n\n").unwrap();

    assert_eq!(parser.retry(), Some(Duration::from_millis(10)));
}

#[test]
fn restart_drops_the_cut_off_event_and_keeps_the_id_and_retry() {
    let mut parser = Parser::default();
    parser.feed(b"id: e1\nretry: 5\n\nevent: late\ndata: half").unwrap();

    parser.restart();
    let events = parser.feed(b"data: whole\n\n").unwrap();

    assert_eq!(events, [event(None, "whole")]);
    assert_eq!(parser.last_event_id(), Some("e1"));
    assert_eq!(parser.retry(), Some(Duration::from_millis(5)));
}
