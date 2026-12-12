use synevyr_protocol::methods::WorkspaceInfo;

use super::{changed, row};

fn workspace(more: bool) -> WorkspaceInfo {
    WorkspaceInfo {
        id: 2,
        name: "Atlas".into(),
        description: "The shop's website.".into(),
        folder: "/home/w".into(),
        files: 3,
        bytes: 42,
        more,
        skills_off: Vec::new(),
    }
}

#[test]
fn row_shows_the_id_name_counts_and_folder() {
    assert_eq!(row(workspace(false)), ["2", "Atlas", "3", "42", "/home/w"]);
}

#[test]
fn row_of_a_count_that_stopped_early_ends_in_a_plus() {
    assert_eq!(row(workspace(true)), ["2", "Atlas", "3+", "42", "/home/w"]);
}

#[test]
fn changed_shows_the_time_in_utc_to_the_minute() {
    assert_eq!(changed(1_796_731_559), "2026-12-08 12:05 UTC");
}

#[test]
fn changed_past_the_last_time_it_can_show_is_the_seconds_as_they_are() {
    assert_eq!(changed(u64::MAX), u64::MAX.to_string());
}
