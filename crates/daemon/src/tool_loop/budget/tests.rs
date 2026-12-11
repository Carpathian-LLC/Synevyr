use std::time::Duration;

use super::{budget_note, words};

#[test]
fn budget_note_after_the_first_turn_counts_the_turns_used_and_left_and_the_time() {
    let note = budget_note(1, 16, Duration::from_secs(3), false);
    let expected = "You've used 1 of your 16 turns, so 15 are left. You've worked for 3 seconds.";
    assert_eq!(note, expected);
}

#[test]
fn budget_note_before_the_last_turn_says_its_calls_wont_run() {
    let note = budget_note(15, 16, Duration::from_secs(61), false);
    assert_eq!(
        note,
        "You've used 15 of your 16 turns, so 1 is left. You've worked for 1 minute. This is \
         your last turn. Tools called in it won't run, so answer in it."
    );
}

#[test]
fn budget_note_before_the_last_turn_toward_a_goal_asks_for_the_report() {
    let note = budget_note(4, 5, Duration::from_secs(10), true);
    assert!(note.ends_with("call run_goal_met in it, or the step ends without the goal met."));
}

#[test]
fn words_counts_seconds_under_a_minute_then_minutes_then_hours_and_minutes() {
    let said = [
        (0, "0 seconds"),
        (1, "1 second"),
        (59, "59 seconds"),
        (60, "1 minute"),
        (3_599, "59 minutes"),
        (3_600, "1 hour"),
        (7_260, "2 hours and 1 minute"),
        (5_400, "1 hour and 30 minutes"),
    ];
    for (seconds, expected) in said {
        assert_eq!(words(Duration::from_secs(seconds)), expected, "{seconds}");
    }
}
