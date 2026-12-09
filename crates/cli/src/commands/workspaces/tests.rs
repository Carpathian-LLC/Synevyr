use synevyr_protocol::methods::WorkspaceInfo;

use super::{changed, named, row};

fn workspace(playbook: Option<&str>, more: bool) -> WorkspaceInfo {
    WorkspaceInfo {
        playbook: playbook.map(str::to_owned),
        folder: "/home/w".into(),
        files: 3,
        bytes: 42,
        more,
    }
}

#[test]
fn row_of_the_general_workspace_says_it_has_no_playbook() {
    assert_eq!(row(workspace(None, false)), ["(no playbook)", "3", "42", "/home/w"]);
}

#[test]
fn row_of_a_count_that_stopped_early_ends_in_a_plus() {
    assert_eq!(row(workspace(Some("Analyst"), true)), ["Analyst", "3+", "42", "/home/w"]);
}

#[test]
fn named_says_whose_workspace_it_is() {
    assert_eq!(named(None), "the general workspace");
    assert_eq!(named(Some("Analyst")), "Analyst's workspace");
}

#[test]
fn changed_shows_the_time_in_utc_to_the_minute() {
    assert_eq!(changed(1_796_731_559), "2026-12-08 12:05 UTC");
}

#[test]
fn changed_past_the_last_time_it_can_show_is_the_seconds_as_they_are() {
    assert_eq!(changed(u64::MAX), u64::MAX.to_string());
}
