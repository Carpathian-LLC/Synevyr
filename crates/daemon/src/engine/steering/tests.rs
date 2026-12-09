use crate::engine::Engine;
use crate::engine::tests::engine_with;
use crate::tools::MAX_PREAUTHORIZED_CALLS;

#[test]
fn steer_of_a_run_not_being_driven_is_none() {
    let engine = Engine::default();
    assert!(engine.steer(7, "Be brief.".into()).is_none());
    assert!(!engine.grant(7, "web.fetch", "r7-0-0-0"));
    assert_eq!(engine.standing(7, "web.fetch"), None);
}

#[tokio::test]
async fn take_steers_takes_each_instruction_once_in_order_and_says_the_model_has_it() {
    let engine = engine_with(1, None);
    let (_, first) = engine.steer(1, "Skip the tests.".into()).unwrap();
    let (_, second) = engine.steer(1, "Be brief.".into()).unwrap();
    assert!(engine.steered(1));
    let taken = engine.take_steers(1);
    let texts: Vec<&str> = taken.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(texts, ["Skip the tests.", "Be brief."]);
    assert!(!engine.steered(1));
    assert!(engine.take_steers(1).is_empty());
    for (_, taken) in taken {
        taken.send(()).unwrap();
    }
    assert_eq!((first.await, second.await), (Ok(()), Ok(())));
}

#[tokio::test]
async fn withdraw_takes_back_only_an_instruction_the_model_hasnt_read() {
    let engine = engine_with(1, None);
    let (first, _) = engine.steer(1, "Skip the tests.".into()).unwrap();
    let (second, took) = engine.steer(1, "Be brief.".into()).unwrap();
    assert!(engine.withdraw(1, first));
    assert!(!engine.withdraw(1, first));
    let taken = engine.take_steers(1);
    assert_eq!(taken.len(), 1);
    assert!(!engine.withdraw(1, second));
    drop(taken);
    assert!(took.await.is_err(), "a run that ends unread drops the instruction");
}

#[test]
fn standing_lets_the_granted_tool_run_up_to_the_limit_and_no_other() {
    let engine = engine_with(1, None);
    assert!(engine.grant(1, "web.fetch", "r1-0-0-0"));
    assert_eq!(engine.standing(1, "math.calculate"), None);
    for _ in 0..MAX_PREAUTHORIZED_CALLS {
        assert_eq!(engine.standing(1, "web.fetch").as_deref(), Some("r1-0-0-0"));
    }
    assert_eq!(engine.standing(1, "web.fetch"), None);
}

#[test]
fn revoke_takes_back_only_the_approval_given_with_that_call() {
    let engine = engine_with(1, None);
    engine.grant(1, "web.fetch", "r1-0-0-0");
    engine.grant(1, "web.fetch", "r1-0-1-0");
    engine.revoke(1, "r1-0-0-0");
    assert_eq!(engine.standing(1, "web.fetch").as_deref(), Some("r1-0-1-0"));
    engine.revoke(1, "r1-0-1-0");
    assert_eq!(engine.standing(1, "web.fetch"), None);
}
