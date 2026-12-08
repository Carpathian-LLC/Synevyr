use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::MAX_MEMORY_CHARS;

use super::{not_found, remembered};

#[test]
fn remembered_trims_the_text_and_keeps_its_lines() {
    let text = remembered("\n Readers are engineers.\nUse US spelling. ").unwrap();
    assert_eq!(text, "Readers are engineers.\nUse US spelling.");
}

#[test]
fn remembered_blank_text_points_at_the_text() {
    let why = remembered(" \n\t ").unwrap_err();
    assert_eq!((why.code, why.field()), (ErrorCode::INVALID_PARAMS, Some("/text")));
}

#[test]
fn remembered_text_at_the_most_characters_is_kept_and_one_more_points_at_the_text() {
    let most = "é".repeat(MAX_MEMORY_CHARS);
    assert_eq!(remembered(&most).unwrap(), most);
    let why = remembered(&format!("{most}a")).unwrap_err();
    assert_eq!((why.code, why.field()), (ErrorCode::INVALID_PARAMS, Some("/text")));
}

#[test]
fn not_found_is_memory_not_found_at_the_id_and_names_it() {
    let why = not_found(42);
    assert_eq!((why.code, why.field()), (ErrorCode::MEMORY_NOT_FOUND, Some("/id")));
    assert!(why.message.contains("42"), "{}", why.message);
}
