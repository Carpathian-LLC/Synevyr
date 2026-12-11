use serde_json::json;

use super::{CONTENT_REFRESH, CONTENT_STATUS, ContentStatus};
use crate::ErrorCode;
use crate::message::decode;
use crate::methods::{CATALOG, Direction, MethodSpec};

fn spec(name: &str) -> &'static MethodSpec {
    CATALOG.iter().find(|spec| spec.name == name).unwrap()
}

#[test]
fn catalog_lists_content_status_and_refresh_as_requests() {
    for name in [CONTENT_STATUS, CONTENT_REFRESH] {
        assert_eq!(spec(name).direction, Direction::Request, "{name}");
        assert_eq!(spec(name).result, "ContentStatus", "{name}");
    }
}

#[test]
fn catalog_content_refresh_is_refused_without_a_sign_in() {
    assert!(spec(CONTENT_REFRESH).errors.contains(&ErrorCode::NOT_SIGNED_IN));
    assert!(!spec(CONTENT_STATUS).errors.contains(&ErrorCode::NOT_SIGNED_IN));
}

#[test]
fn content_status_is_tagged_by_state_in_snake_case() {
    let up_to_date = ContentStatus::UpToDate { playbooks: 2, skills: 3, checked_at: 10 };
    let wire = json!({"state": "up_to_date", "playbooks": 2, "skills": 3, "checked_at": 10});
    assert_eq!(serde_json::to_value(&up_to_date).unwrap(), wire);
    let failed = ContentStatus::Failed { problem: "No connection.".into() };
    let wire = json!({"state": "failed", "problem": "No connection."});
    assert_eq!(serde_json::to_value(&failed).unwrap(), wire);
    let states = [
        (ContentStatus::NotDownloaded, "not_downloaded"),
        (ContentStatus::Downloading, "downloading"),
    ];
    for (status, state) in states {
        assert_eq!(serde_json::to_value(&status).unwrap(), json!({"state": state}));
    }
}

#[test]
fn content_status_reads_back_what_it_writes() {
    let status = ContentStatus::UpToDate { playbooks: 1, skills: 0, checked_at: 5 };
    let value = serde_json::to_value(&status).unwrap();
    assert_eq!(decode::<ContentStatus>(CONTENT_STATUS, value).unwrap(), status);
}

#[test]
fn content_status_starts_not_downloaded() {
    assert_eq!(ContentStatus::default(), ContentStatus::NotDownloaded);
}
