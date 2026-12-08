use synevyr_protocol::methods::Grade;

use super::{MAX_PREAUTHORIZED_CALLS, Preauthorized};

#[test]
fn preauthorized_runs_a_g2_call_of_a_listed_tool_unasked() {
    assert!(Preauthorized::allowing(&["web.fetch"]).runs_unasked("web.fetch", Grade::G2));
}

#[test]
fn preauthorized_never_runs_a_g3_call_unasked_even_of_a_listed_tool() {
    assert!(!Preauthorized::allowing(&["web.fetch"]).runs_unasked("web.fetch", Grade::G3));
}

#[test]
fn preauthorized_asks_for_a_g2_call_of_a_tool_it_does_not_list() {
    assert!(!Preauthorized::allowing(&["web.fetch"]).runs_unasked("time.now", Grade::G2));
    assert!(!Preauthorized::default().runs_unasked("web.fetch", Grade::G2));
}

#[test]
fn preauthorized_runs_calls_below_g2_unasked_without_counting_them() {
    let mut allowed = Preauthorized::allowing(&["web.fetch"]);
    for _ in 0..=MAX_PREAUTHORIZED_CALLS {
        assert!(allowed.runs_unasked("web.fetch", Grade::G1));
    }
    assert!(Preauthorized::default().runs_unasked("time.now", Grade::G0));
    assert!(allowed.runs_unasked("web.fetch", Grade::G2));
}

#[test]
fn preauthorized_asks_from_the_call_past_the_limit_on_for_that_tool_alone() {
    let mut allowed = Preauthorized::allowing(&["web.fetch", "math.calculate"]);
    for _ in 0..MAX_PREAUTHORIZED_CALLS {
        assert!(allowed.runs_unasked("web.fetch", Grade::G2));
    }
    assert!(!allowed.runs_unasked("web.fetch", Grade::G2));
    assert!(!allowed.runs_unasked("web.fetch", Grade::G2));
    assert!(allowed.runs_unasked("math.calculate", Grade::G2));
}
