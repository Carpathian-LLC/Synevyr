use std::collections::BTreeSet;

use rusqlite::Connection;

use super::{playbook_content, skill_content};
use crate::state::Store;
use crate::state::tests::migrated_before;

/// Every playbook and skill Carpathian now sends instead of Synevyr, as the Carpathian builder
/// moved them.
const MOVED_PLAYBOOKS: [&str; 16] = [
    "API spec reviewer",
    "API tester",
    "Blue team",
    "Cloud config reviewer",
    "Detection engineer",
    "Header reviewer",
    "Incident responder",
    "Infrastructure code reviewer",
    "Network assessor",
    "Passive recon",
    "Scan planner",
    "Scanner triage",
    "Server hardening reviewer",
    "Surface mapper",
    "Vulnerability researcher",
    "Web app tester",
];
const MOVED_SKILLS: [&str; 18] = [
    "API spec review",
    "API test plan",
    "Advisory matching",
    "Asset inventory",
    "Attack surface ranking",
    "Detection rule writing",
    "HTTP header review",
    "Hardening baseline",
    "Incident timeline",
    "Infrastructure code review",
    "Least privilege review",
    "Phishing triage",
    "Public source recon",
    "Scan planning",
    "Scan reading",
    "Scanner finding triage",
    "Scope check",
    "Web test plan",
];

/// A flagged starter playbook named Probe that includes the flagged skill Probe steps, and a
/// flagged skill Spare no playbook includes.
const STARTERS: &str = "
    INSERT INTO skills (name, category, description, text, updated_at, starter) VALUES
        ('Probe steps', 'Defense', 'Steps.', 'Do the steps.', 1, 1),
        ('Spare', 'Defense', 'Spare.', 'Spare text.', 1, 1);
    INSERT INTO playbooks (name, category, description, instructions, model, updated_at, starter)
        VALUES ('Probe', 'Defense', 'Probes.', 'Probe it.', NULL, 1, 1);
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
        VALUES ('Probe', 0, 'time.now', 0);
    INSERT INTO playbook_skills (playbook, position, skill) VALUES ('Probe', 0, 'Probe steps');
";

/// Lists Probe, Probe steps and Spare in `retired` with the digests of their content now.
fn listed_as_shipped(connection: &Connection) -> rusqlite::Result<()> {
    let sql = concat!(
        "CREATE TEMP TABLE retired (kind TEXT NOT NULL, name TEXT NOT NULL, digest TEXT NOT NULL);
         INSERT INTO retired SELECT 'playbook', name, synevyr_digest(",
        super::playbook_content!(),
        ") FROM playbooks WHERE name = 'Probe';
         INSERT INTO retired SELECT 'skill', name, synevyr_digest(",
        super::skill_content!(),
        ") FROM skills WHERE name IN ('Probe steps', 'Spare');"
    );
    connection.execute_batch(sql)
}

/// Each playbook or skill name that stays, with its starter flag.
type Flagged = Vec<(String, i64)>;

/// A store at the schema retiring was written for, holding [`STARTERS`], listed as shipped,
/// then changed by `change` and retired. Returns each playbook and skill named in [`STARTERS`]
/// that stays, with its flag.
fn retired_after(change: &str) -> (Flagged, Flagged) {
    let folder = tempfile::tempdir().unwrap();
    let connection = migrated_before(&folder.path().join("state.sqlite3"), super::MIGRATION);
    connection.execute_batch(STARTERS).unwrap();
    listed_as_shipped(&connection).unwrap();
    connection.execute_batch(change).unwrap();
    connection.execute_batch(super::retiring!()).unwrap();
    let rows = |sql: &str| -> Flagged {
        let mut statement = connection.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    };
    let playbooks = rows("SELECT name, starter FROM playbooks WHERE name = 'Probe'");
    let skills = rows(
        "SELECT name, starter FROM skills WHERE name IN ('Probe steps', 'Spare') ORDER BY name",
    );
    (playbooks, skills)
}

#[test]
fn retiring_a_starter_as_it_shipped_deletes_it_and_the_skills_it_alone_included() {
    let (playbooks, skills) = retired_after("");
    assert_eq!(playbooks, []);
    assert_eq!(skills, []);
}

#[test]
fn retiring_a_starter_the_person_edited_keeps_it_as_their_own() {
    let edit = "UPDATE playbooks SET instructions = 'Probe it gently.' WHERE name = 'Probe';";
    let (playbooks, skills) = retired_after(edit);
    assert_eq!(playbooks, [("Probe".to_owned(), 0)]);
    assert_eq!(skills, [("Probe steps".to_owned(), 0)]);
}

#[test]
fn retiring_a_starter_whose_tools_or_skills_changed_keeps_it() {
    let tools = "UPDATE playbook_tools SET preauthorized = 1 WHERE playbook = 'Probe';";
    assert_eq!(retired_after(tools).0, [("Probe".to_owned(), 0)]);
    let skills = "DELETE FROM playbook_skills WHERE playbook = 'Probe';";
    assert_eq!(retired_after(skills).0, [("Probe".to_owned(), 0)]);
}

#[test]
fn retiring_a_skill_the_person_edited_keeps_it_as_their_own() {
    let edit = "UPDATE skills SET text = 'Spare text, changed.' WHERE name = 'Spare';";
    assert_eq!(retired_after(edit).1, [("Spare".to_owned(), 0)]);
}

#[test]
fn retiring_a_starter_with_memories_keeps_it_and_them() {
    let memory = "INSERT INTO memories (playbook, text, state, updated_at)
        VALUES ('Probe', 'The lab is 10.0.0.0/24.', 'kept', 1);";
    let (playbooks, skills) = retired_after(memory);
    assert_eq!(playbooks, [("Probe".to_owned(), 0)]);
    assert_eq!(skills, [("Probe steps".to_owned(), 0)]);
}

#[test]
fn retiring_leaves_a_persons_own_playbook_under_a_retired_name_alone() {
    let own = "UPDATE playbooks SET starter = 0 WHERE name = 'Probe';";
    let (playbooks, _) = retired_after(own);
    assert_eq!(playbooks, [("Probe".to_owned(), 0)]);
}

#[tokio::test]
async fn retiring_lists_exactly_the_starters_carpathian_now_sends() {
    let store = Store::in_memory().unwrap();
    let listed = store.run(|connection| {
        let sql = concat!(super::retired_listing!(), "SELECT kind, name FROM retired;");
        let (create, select) = sql.rsplit_once("SELECT kind").unwrap();
        connection.execute_batch(create)?;
        let mut statement = connection.prepare(&format!("SELECT kind{select}"))?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<(String, String)>>>()
    });
    let listed = listed.await.unwrap();
    let of = |kind: &str| -> BTreeSet<&str> {
        listed.iter().filter(|(k, _)| k == kind).map(|(_, name)| name.as_str()).collect()
    };
    assert_eq!(of("playbook"), BTreeSet::from(MOVED_PLAYBOOKS));
    assert_eq!(of("skill"), BTreeSet::from(MOVED_SKILLS));
}

#[tokio::test]
async fn a_new_store_holds_none_of_the_starters_carpathian_now_sends() {
    let store = Store::in_memory().unwrap();
    let playbooks: BTreeSet<String> =
        store.playbooks().await.unwrap().into_iter().map(|info| info.playbook.name).collect();
    let skills: BTreeSet<String> =
        store.skills().await.unwrap().into_iter().map(|info| info.skill.name).collect();
    for name in MOVED_PLAYBOOKS {
        assert!(!playbooks.contains(name), "{name} is still a starter");
    }
    for name in MOVED_SKILLS {
        assert!(!skills.contains(name), "{name} is still a starter");
    }
    for kept in ["Severity rating", "Source checking", "Finding write-up"] {
        assert!(skills.contains(kept), "{kept} left with the gated starters");
    }
}
