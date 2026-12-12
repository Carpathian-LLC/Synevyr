use std::time::Duration;

use jiff::Timestamp;
use synevyr_protocol::methods::LevelStatus;
use tokio::time::Instant;

use super::{
    Decided, Decision, ENTITLEMENT_MAX_AGE, Ladder, Level, OFFLINE_GRACE, PROPOSED, closes_at,
    fresh, trusted,
};

/// The moment every expiry in these tests is measured against.
const NOW: &str = "2026-12-09T12:00:00Z";

fn now() -> Timestamp {
    NOW.parse().unwrap()
}

fn level(id: &str, rank: u32, open: bool, categories: &[&str]) -> Level {
    Level {
        id: id.into(),
        name: id.to_uppercase(),
        description: String::new(),
        rank,
        open,
        categories: categories.iter().map(|&c| c.into()).collect(),
    }
}

fn decided(level: &str, status: Decided) -> Decision {
    let reason = (status == Decided::Denied).then(|| "Out of scope.".to_owned());
    Decision { level: level.into(), status, reason, expires_at: None }
}

fn approved_until(level: &str, expires_at: &str) -> Decision {
    Decision { expires_at: Some(expires_at.into()), ..decided(level, Decided::Approved) }
}

#[test]
fn ladder_proposed_has_basic_defense_team_and_red_team_in_rank_order() {
    let levels = Ladder::proposed().infos(&[], now());
    let ids: Vec<&str> = levels.iter().map(|level| level.id.as_str()).collect();
    assert_eq!(ids, ["basic", "defense-team", "red-team"]);
    assert!(levels.first().unwrap().open);
}

#[test]
fn ladder_proposed_passes_the_checks_carpathian_s_own_ladder_must_pass() {
    let proposed = Ladder::proposed();
    assert_eq!(Ladder::checked(proposed.0.clone()), Ok(proposed));
}

#[test]
fn ladder_proposed_gates_defense_at_defense_team_and_security_testing_at_red_team() {
    let ladder = Ladder::proposed();
    assert_eq!(ladder.gate("Defense").unwrap().id, "defense-team");
    assert_eq!(ladder.gate("Security Testing").unwrap().id, "red-team");
    for open in ["Research", "Writing", "Data"] {
        assert!(ladder.gate(open).is_none(), "{open}");
    }
}

#[test]
fn ladder_proposed_names_only_the_five_categories() {
    let named: Vec<&str> = PROPOSED.iter().flat_map(|level| level.categories).copied().collect();
    assert_eq!(named, ["Research", "Writing", "Data", "Defense", "Security Testing"]);
}

#[test]
fn ladder_gate_matches_the_category_trimmed_and_without_case() {
    let ladder = Ladder::proposed();
    assert_eq!(ladder.gate("  security testing ").unwrap().id, "red-team");
}

#[test]
fn ladder_gate_is_none_for_a_category_no_level_names() {
    assert!(Ladder::proposed().gate("Gardening").is_none());
    assert!(Ladder::proposed().gate("").is_none());
}

#[test]
fn ladder_gate_names_the_lowest_level_when_two_could_grant_it() {
    let levels = vec![level("high", 5, false, &["Defense"]), level("low", 2, false, &["Other"])];
    let ladder = Ladder::checked(levels).unwrap();
    assert_eq!(ladder.infos(&[], now()).first().unwrap().id, "low");
    assert_eq!(ladder.gate("defense").unwrap().id, "high");
}

#[test]
fn ladder_checked_refuses_a_repeated_id_rank_or_category() {
    let twice = vec![level("a", 0, true, &[]), level("a", 1, false, &[])];
    assert!(Ladder::checked(twice).unwrap_err().contains("id"));
    let ranks = vec![level("a", 1, true, &[]), level("b", 1, false, &[])];
    assert!(Ladder::checked(ranks).unwrap_err().contains("rank"));
    let shared = vec![level("a", 0, false, &["Data"]), level("b", 1, false, &[" data"])];
    assert!(Ladder::checked(shared).unwrap_err().contains("the category data"));
}

#[test]
fn ladder_checked_refuses_an_id_outside_lowercase_letters_digits_and_hyphens() {
    for id in ["", "Red Team", "red_team", "red/team"] {
        assert!(Ladder::checked(vec![level(id, 0, false, &[])]).is_err(), "{id:?}");
    }
}

#[test]
fn ladder_checked_refuses_an_empty_ladder() {
    assert!(Ladder::checked(Vec::new()).is_err());
}

#[test]
fn ladder_grants_a_level_to_its_approval_or_any_higher_one() {
    let ladder = Ladder::proposed();
    let defense = ladder.find("defense-team").unwrap();
    assert!(!ladder.grants(&[], defense, now()));
    assert!(ladder.grants(&[decided("defense-team", Decided::Approved)], defense, now()));
    assert!(ladder.grants(&[decided("red-team", Decided::Approved)], defense, now()));
    let red = ladder.find("red-team").unwrap();
    assert!(!ladder.grants(&[decided("defense-team", Decided::Approved)], red, now()));
}

#[test]
fn ladder_grants_never_counts_a_pending_or_denied_level() {
    let ladder = Ladder::proposed();
    let red = ladder.find("red-team").unwrap();
    assert!(!ladder.grants(&[decided("red-team", Decided::Pending)], red, now()));
    assert!(!ladder.grants(&[decided("red-team", Decided::Denied)], red, now()));
}

#[test]
fn ladder_grants_an_open_level_to_everyone() {
    let ladder = Ladder::proposed();
    assert!(ladder.grants(&[], ladder.find("basic").unwrap(), now()));
}

#[test]
fn ladder_grants_an_approval_until_its_expiry_passes() {
    let ladder = Ladder::proposed();
    let red = ladder.find("red-team").unwrap();
    let lasting = approved_until("red-team", "2026-12-09T12:00:00.000001Z");
    assert!(ladder.grants(&[lasting], red, now()));
    assert!(!ladder.grants(&[approved_until("red-team", NOW)], red, now()));
    let defense = ladder.find("defense-team").unwrap();
    assert!(!ladder.grants(&[approved_until("red-team", "2026-12-01T00:00:00Z")], defense, now()));
}

#[test]
fn ladder_grants_never_counts_an_approval_whose_expiry_it_cannot_read() {
    let ladder = Ladder::proposed();
    let red = ladder.find("red-team").unwrap();
    for expiry in ["", "next week", "2027-01-01", "2027-01-01T00:00:00+00:00Z"] {
        assert!(!ladder.grants(&[approved_until("red-team", expiry)], red, now()), "{expiry:?}");
    }
}

#[test]
fn ladder_infos_show_an_ended_approval_as_ended_with_the_day_it_ended() {
    let ladder = Ladder::proposed();
    let decisions = [approved_until("red-team", "2026-12-01T08:30:00Z")];
    let infos = ladder.infos(&decisions, now());
    let statuses: Vec<LevelStatus> = infos.iter().map(|info| info.status).collect();
    assert_eq!(statuses, [LevelStatus::Included, LevelStatus::NotRequested, LevelStatus::Ended]);
    assert_eq!(infos.last().unwrap().reason.as_deref(), Some("2026-12-01"));
}

#[test]
fn ladder_infos_show_an_approval_with_an_unreadable_expiry_as_denied() {
    let ladder = Ladder::proposed();
    let infos = ladder.infos(&[approved_until("defense-team", "soon")], now());
    let defense = infos.get(1).unwrap();
    assert_eq!(defense.status, LevelStatus::Denied);
    assert!(defense.reason.as_deref().unwrap().contains("Apply again"));
}

#[test]
fn ladder_infos_show_a_lasting_approval_as_approved() {
    let ladder = Ladder::proposed();
    let infos = ladder.infos(&[approved_until("red-team", "2027-03-01T00:00:00.123456Z")], now());
    let statuses: Vec<LevelStatus> = infos.iter().map(|info| info.status).collect();
    assert_eq!(statuses, [LevelStatus::Included, LevelStatus::Included, LevelStatus::Approved]);
}

#[test]
fn ladder_infos_show_each_status_and_the_denial_reason() {
    let ladder = Ladder::proposed();
    let infos = ladder.infos(&[decided("red-team", Decided::Denied)], now());
    let statuses: Vec<LevelStatus> = infos.iter().map(|info| info.status).collect();
    assert_eq!(statuses, [LevelStatus::Included, LevelStatus::NotRequested, LevelStatus::Denied]);
    assert_eq!(infos.last().unwrap().reason.as_deref(), Some("Out of scope."));
}

#[test]
fn ladder_infos_include_every_level_below_an_approved_one() {
    let ladder = Ladder::proposed();
    let decisions =
        [decided("defense-team", Decided::Denied), decided("red-team", Decided::Approved)];
    let statuses: Vec<LevelStatus> =
        ladder.infos(&decisions, now()).iter().map(|info| info.status).collect();
    assert_eq!(statuses, [LevelStatus::Included, LevelStatus::Included, LevelStatus::Approved]);
}

#[test]
fn ladder_infos_show_a_pending_application() {
    let ladder = Ladder::proposed();
    let infos = ladder.infos(&[decided("defense-team", Decided::Pending)], now());
    assert_eq!(infos.get(1).unwrap().status, LevelStatus::Pending);
    assert_eq!(infos.get(1).unwrap().reason, None);
}

#[test]
fn fresh_holds_until_the_max_age_passes() {
    let fetched = Instant::now();
    assert!(fresh(Some(fetched), fetched + ENTITLEMENT_MAX_AGE));
    let later = fetched + ENTITLEMENT_MAX_AGE + Duration::from_secs(1);
    assert!(!fresh(Some(fetched), later));
    assert!(!fresh(None, fetched));
}

#[test]
fn trusted_holds_through_the_offline_grace_and_ends_after() {
    let confirmed = now();
    let grace = i64::try_from(OFFLINE_GRACE.as_secs()).unwrap();
    let last = Timestamp::from_second(confirmed.as_second() + grace).unwrap();
    assert!(trusted(Some(confirmed), last));
    let after = Timestamp::from_second(confirmed.as_second() + grace + 1).unwrap();
    assert!(!trusted(Some(confirmed), after));
    assert!(!trusted(None, confirmed));
}

#[test]
fn closes_at_is_the_end_of_the_offline_grace() {
    let confirmed = now();
    let grace = OFFLINE_GRACE.as_secs();
    assert_eq!(closes_at(confirmed), u64::try_from(confirmed.as_second()).unwrap() + grace);
}
