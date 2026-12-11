//! The fake's `GET /content`: the playbooks and skills on each level the person holds, with a
//! revision that changes whenever any of it does, as Carpathian's `content_for` sends them.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use jiff::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::api::{bearer, unauthorized};
use super::{Answer, CarpathianVisit, State};

/// What the fake sends by default: two Defense Team skills and a playbook that includes one of
/// them and the Basic skill Severity rating, with a model Play and an approval, and a Red Team
/// skill and a playbook with no Plays that includes it, the Defense Team skill Scope check, and
/// the Basic skill Finding write-up.
#[must_use]
pub fn sample_content() -> Value {
    json!({
        "playbooks": [
            {
                "id": "incident-response", "level": "defense-team", "name": "Incident Response",
                "description": "Works an incident from first alert to report.",
                "category": "Defense",
                "instructions": "Work the incident the person describes, one step at a time.",
                "skills": ["Incident timeline", "Severity rating"],
                "tools": ["time.now"], "model": null,
                "plays": [
                    {
                        "name": "Gather the facts", "kind": "model",
                        "instructions": "List what happened, when, and what it touched.",
                    },
                    { "name": "Wait for my OK", "kind": "approval", "instructions": "" },
                ],
            },
            {
                "id": "web-app-testing", "level": "red-team", "name": "Web App Testing",
                "description": "Tests a web app the person may test.",
                "category": "Security Testing",
                "instructions": "Test only apps the person owns or may test in writing.",
                "skills": ["Scope check", "Web test plan", "Finding write-up"],
                "tools": ["web.fetch"], "model": null,
            },
        ],
        "skills": [
            {
                "id": "incident-timeline", "level": "defense-team", "name": "Incident timeline",
                "description": "Orders what happened by time.", "category": "Defense",
                "instructions": "List each event with its time, source and what it shows.",
            },
            {
                "id": "scope-check", "level": "defense-team", "name": "Scope check",
                "description": "Confirms a target is in scope.", "category": "Defense",
                "instructions": "Confirm the person may test the target before anything else.",
            },
            {
                "id": "web-test-plan", "level": "red-team", "name": "Web test plan",
                "description": "Plans a web app test.", "category": "Security Testing",
                "instructions": "Map the app, then list the checks in the order to run them.",
            },
        ],
    })
}

/// `GET /content`: the published items on each level the person holds, or 304 when
/// `If-None-Match` names the revision.
pub(super) fn content(state: &State, visit: &CarpathianVisit) -> Answer {
    if !bearer(state, visit) {
        return unauthorized();
    }
    let held = held(state);
    let on_held = |kind: &str| -> Vec<Value> {
        let items = state.settings.content.get(kind).and_then(Value::as_array);
        let level = |item: &Value| item.get("level").and_then(Value::as_str).map(str::to_owned);
        let on = |item: &&Value| level(item).is_some_and(|level| held.contains(&level));
        items.into_iter().flatten().filter(on).cloned().collect()
    };
    let skills = on_held("skills");
    let playbooks =
        on_held("playbooks").into_iter().map(|playbook| named(playbook, state, &skills));
    let payload = json!({ "playbooks": playbooks.collect::<Vec<_>>(), "skills": skills });
    let revision = revision_of(&payload);
    let tag = ("etag".to_owned(), format!("\"{revision}\""));
    let asked = visit.headers.get("if-none-match").map(String::as_str);
    if matches(asked.unwrap_or_default(), &revision) {
        return Answer { status: 304, headers: vec![tag], body: String::new() };
    }
    let body = json!({
        "playbooks": payload.get("playbooks"),
        "skills": payload.get("skills"),
        "revision": revision,
    });
    let mut answer = Answer::json(200, &body);
    answer.headers.push(tag);
    answer
}

/// `playbook` with only the skill names the person receives, or that Carpathian doesn't send
/// at all because Synevyr keeps them, as Carpathian filters them.
fn named(mut playbook: Value, state: &State, received: &[Value]) -> Value {
    let name_of = |item: &Value| item.get("name").and_then(Value::as_str).map(str::to_lowercase);
    let received: HashSet<String> = received.iter().filter_map(name_of).collect();
    let skills = state.settings.content.get("skills").and_then(Value::as_array);
    let gated: HashSet<String> = skills.into_iter().flatten().filter_map(name_of).collect();
    if let Some(names) = playbook.get_mut("skills").and_then(Value::as_array_mut) {
        names.retain(|name| {
            let name = name.as_str().unwrap_or_default().to_lowercase();
            received.contains(&name) || !gated.contains(&name)
        });
    }
    playbook
}

/// The levels the person holds now: each level needing an application up to the highest one
/// approved and not yet ended, since a level includes every level below it.
fn held(state: &State) -> HashSet<String> {
    let levels = state.settings.levels.get("levels").and_then(Value::as_array);
    let levels: Vec<&Value> = levels.into_iter().flatten().collect();
    let rank = |level: &Value| level.get("rank").and_then(Value::as_u64).unwrap_or_default();
    let ranks: HashMap<&str, u64> =
        levels.iter().filter_map(|level| Some((level.get("id")?.as_str()?, rank(level)))).collect();
    let lasting = |decision: &&Value| {
        let approved = decision.get("status") == Some(&json!("approved"));
        let ends = decision.get("expires_at").and_then(Value::as_str);
        let ended = ends.and_then(|ends| ends.parse::<Timestamp>().ok());
        approved && ended.is_none_or(|ended| ended > Timestamp::now())
    };
    let highest = state
        .decisions
        .values()
        .filter(lasting)
        .filter_map(|decision| ranks.get(decision.get("level")?.as_str()?).copied())
        .max();
    let Some(highest) = highest else {
        return HashSet::new();
    };
    let open = |level: &Value| level.get("open") == Some(&json!(true));
    let id = |level: &Value| level.get("id").and_then(Value::as_str).map(str::to_owned);
    let gated = |level: &&Value| !open(level) && rank(level) <= highest;
    levels.into_iter().filter(gated).filter_map(id).collect()
}

/// The SHA-256 of `payload`'s JSON, in lowercase hex.
fn revision_of(payload: &Value) -> String {
    let digest = Sha256::digest(payload.to_string().as_bytes());
    digest.iter().fold(String::new(), |mut text, byte| {
        // Writing to a String never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Whether an `If-None-Match` header names `revision`, bare, quoted or weak, alone or in a
/// list, or is `*`.
fn matches(header: &str, revision: &str) -> bool {
    header.split(',').map(str::trim).filter(|tag| !tag.is_empty()).any(|tag| {
        let tag = tag.strip_prefix("W/").unwrap_or(tag).trim_matches('"');
        tag == revision || tag == "*"
    })
}
