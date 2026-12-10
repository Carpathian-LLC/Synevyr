use synevyr_protocol::methods::{ChatMessage, GoalVerdict, Role};

use super::{NONE_GIVEN, NOT_A_VERDICT, check_request, verdict};

fn said(role: Role, content: &str) -> ChatMessage {
    ChatMessage { role, content: content.to_owned(), echo: None }
}

#[test]
fn verdict_met_with_a_reason_is_met() {
    let check = verdict(r#"{"met": true, "reason": "The tests pass."}"#);
    assert_eq!(check.verdict, GoalVerdict::Met);
    assert_eq!(check.reason, "The tests pass.");
}

#[test]
fn verdict_not_met_carries_its_reason() {
    let check = verdict("  {\"met\": false, \"reason\": \"No tests ran.\"}\n");
    assert_eq!(check.verdict, GoalVerdict::NotMet);
    assert_eq!(check.reason, "No tests ran.");
}

#[test]
fn verdict_in_one_fenced_block_is_read() {
    let check = verdict("```json\n{\"met\": true, \"reason\": \"Done.\"}\n```");
    assert_eq!(check.verdict, GoalVerdict::Met);
}

#[test]
fn verdict_that_isnt_the_json_asked_for_is_unchecked_never_met() {
    for reply in [
        "Yes, the goal is met.",
        r#"{"met": "yes", "reason": "Done."}"#,
        r#"{"met": true}"#,
        r#"{"met": true, "reason": "  "}"#,
        r#"{"met": true, "reason": "Done.", "grade": "G0"}"#,
        r#"Sure: {"met": true, "reason": "Done."}"#,
        "",
    ] {
        let check = verdict(reply);
        assert_eq!(check.verdict, GoalVerdict::Unchecked, "{reply}");
        assert_eq!(check.reason, NOT_A_VERDICT, "{reply}");
    }
}

#[test]
fn check_request_holds_only_the_goal_input_answer_and_summary() {
    let opening = [said(Role::System, "Sum the numbers."), said(Role::User, "1 2 3")];
    let messages = check_request(&opening, "It's 6.", "Added them.");
    let roles: Vec<Role> = messages.iter().map(|said| said.role).collect();
    assert_eq!(roles, [Role::System, Role::User]);
    let asked = &messages[1].content;
    for part in
        ["Goal:\nSum the numbers.", "Input:\n1 2 3", "wrote:\nIt's 6.", "summary:\nAdded them."]
    {
        assert!(asked.contains(part), "{part} missing from {asked}");
    }
}

#[test]
fn check_request_names_an_empty_part_as_none() {
    let messages = check_request(&[said(Role::User, "data")], "  ", "Did it.");
    let asked = &messages[1].content;
    assert!(asked.contains(&format!("Goal:\n{NONE_GIVEN}")), "{asked}");
    assert!(asked.contains(&format!("wrote:\n{NONE_GIVEN}")), "{asked}");
}
