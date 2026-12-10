use std::cell::Cell;
use std::future::Future;
use std::pin::pin;

use serde_json::json;
use synevyr_protocol::methods::{CallStatus, Grade, ToolCallInfo};
use tokio::sync::Mutex;
use tokio::sync::mpsc::{self, UnboundedSender};

use super::{
    Cursor, Lines, answer_piece, approves, decision, end_line, line_end, parse_auto, parse_grade,
    shown,
};
use crate::output;

/// A `web.fetch` call in `status`.
fn fetch(status: CallStatus) -> ToolCallInfo {
    ToolCallInfo {
        id: "c-1-0-0".into(),
        tool: "web.fetch".into(),
        grade: Grade::G2,
        arguments: json!({ "url": "https://example.com/" }),
        status,
        result: None,
        grant: None,
    }
}

/// A terminal to type lines into.
fn terminal() -> (UnboundedSender<String>, Lines) {
    let (typed, lines) = mpsc::unbounded_channel();
    (typed, Mutex::new(lines))
}

/// Whether `future` is still waiting after it's polled once, which starts it.
async fn waits<F: Future + Unpin>(future: &mut F) -> bool {
    tokio::select! {
        biased;
        _ = future => false,
        () = std::future::ready(()) => true,
    }
}

#[test]
fn parse_grade_reads_each_grade_in_either_case() {
    for grade in Grade::ALL {
        assert_eq!(parse_grade(grade.as_str()), Ok(grade));
        assert_eq!(parse_grade(&grade.as_str().to_ascii_lowercase()), Ok(grade));
    }
}

#[test]
fn parse_grade_of_no_grade_names_the_grades_there_are() {
    assert_eq!(parse_grade("G4"), Err("Give G0, G1, G2 or G3.".to_owned()));
}

#[test]
fn parse_auto_reads_on_and_off_in_either_case() {
    let read = ["on", "ON", "off", "Off"].map(parse_auto);
    assert_eq!(read, [Ok(true), Ok(true), Ok(false), Ok(false)]);
}

#[test]
fn parse_auto_of_anything_else_asks_for_on_or_off() {
    assert_eq!(parse_auto("yes"), Err("Give on or off.".to_owned()));
}

#[test]
fn approves_y_or_yes_in_any_case_with_space_around_it() {
    for answer in ["y", "Y", "yes", "YES", " yes \r"] {
        assert!(approves(answer), "{answer:?}");
    }
}

#[test]
fn approves_nothing_else() {
    for answer in ["", "n", "no", "yeah", "y y"] {
        assert!(!approves(answer), "{answer:?}");
    }
}

#[test]
fn decision_of_a_call_that_is_not_waiting_is_none_and_prints_nothing() {
    let (_typed, lines) = terminal();
    let cursor = Cell::new(Cursor::MidLine);
    for status in [CallStatus::Pending, CallStatus::Running, CallStatus::Done] {
        assert!(decision(&fetch(status), Some(&lines), &cursor).is_none(), "{status:?}");
    }
    assert_eq!(cursor.get(), Cursor::MidLine);
}

#[tokio::test]
async fn decision_at_a_terminal_ignores_a_line_typed_before_the_question() {
    let (typed, lines) = terminal();
    typed.send("y".into()).unwrap();
    let cursor = Cell::new(Cursor::LineStart);
    let mut decided = pin!(decision(&fetch(CallStatus::Waiting), Some(&lines), &cursor).unwrap());
    assert!(waits(&mut decided).await);
    typed.send("n".into()).unwrap();
    assert!(!decided.await);
}

#[tokio::test]
async fn decision_at_a_terminal_approves_on_yes_and_the_answer_goes_on_below_the_question() {
    let (typed, lines) = terminal();
    let cursor = Cell::new(Cursor::MidLine);
    let mut decided = pin!(decision(&fetch(CallStatus::Waiting), Some(&lines), &cursor).unwrap());
    assert!(waits(&mut decided).await);
    assert_eq!(cursor.get(), Cursor::MidLine, "the question waits on its line");
    typed.send("yes".into()).unwrap();
    assert!(decided.await);
    assert_eq!(cursor.get(), Cursor::BelowCall);
}

#[tokio::test]
async fn decision_at_a_terminal_that_closes_declines_and_leaves_the_question_line_open() {
    let (typed, lines) = terminal();
    let cursor = Cell::new(Cursor::LineStart);
    let decided = decision(&fetch(CallStatus::Waiting), Some(&lines), &cursor).unwrap();
    drop(typed);
    assert!(!decided.await);
    assert_eq!(cursor.get(), Cursor::MidLine);
}

#[tokio::test]
async fn decision_without_a_terminal_declines_and_the_answer_goes_on_below_the_notice() {
    let cursor = Cell::new(Cursor::MidLine);
    let decided = decision(&fetch(CallStatus::Waiting), None, &cursor).unwrap();
    assert_eq!(cursor.get(), Cursor::BelowCall);
    assert!(!decided.await);
}

#[test]
fn shown_below_a_call_drops_the_one_newline_the_call_ended_already() {
    assert_eq!(shown(Cursor::BelowCall, "\n\nIt is 42."), "\nIt is 42.");
    assert_eq!(shown(Cursor::BelowCall, "It is 42."), "It is 42.");
    for cursor in [Cursor::LineStart, Cursor::MidLine] {
        assert_eq!(shown(cursor, "\n\nIt is 42."), "\n\nIt is 42.", "{cursor:?}");
    }
}

#[test]
fn answer_piece_leaves_the_cursor_where_its_text_ends() {
    let cursor = Cell::new(Cursor::LineStart);
    answer_piece(&cursor, "It is");
    assert_eq!(cursor.get(), Cursor::MidLine);
    answer_piece(&cursor, " 42.\n");
    assert_eq!(cursor.get(), Cursor::LineStart);
    cursor.set(Cursor::BelowCall);
    answer_piece(&cursor, "\n");
    assert_eq!(cursor.get(), Cursor::LineStart, "the newline below a call is spent");
}

#[test]
fn answer_piece_with_no_text_leaves_the_cursor_where_it_was() {
    for at in [Cursor::BelowCall, Cursor::HeldReturn] {
        let cursor = Cell::new(at);
        answer_piece(&cursor, "");
        assert_eq!(cursor.get(), at);
    }
}

#[test]
fn answer_piece_ending_in_a_return_holds_it_until_the_next_piece_decides_it() {
    let cursor = Cell::new(Cursor::LineStart);
    answer_piece(&cursor, "It is 42.\r");
    assert_eq!(cursor.get(), Cursor::HeldReturn);
    answer_piece(&cursor, "\n");
    assert_eq!(cursor.get(), Cursor::LineStart, "the pair ended the line");
    answer_piece(&cursor, "\r");
    answer_piece(&cursor, "Or 43.");
    assert_eq!(cursor.get(), Cursor::MidLine, "the return alone shows as its escape");
}

#[test]
fn end_line_after_a_held_return_shows_it_and_ends_the_line() {
    let printed = line_end(Cursor::HeldReturn).map(output::shown_line);
    assert_eq!(printed.as_deref(), Some("\\u{d}\n"));
    let cursor = Cell::new(Cursor::HeldReturn);
    end_line(&cursor);
    assert_eq!(cursor.get(), Cursor::LineStart);
}

#[test]
fn end_line_ends_a_line_left_open_and_prints_nothing_at_the_start_of_one() {
    assert_eq!(line_end(Cursor::MidLine).map(output::shown_line).as_deref(), Some("\n"));
    assert_eq!(line_end(Cursor::LineStart), None);
    assert_eq!(line_end(Cursor::BelowCall), None);
}
