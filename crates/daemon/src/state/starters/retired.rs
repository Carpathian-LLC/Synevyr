//! Migration 25: the Defense and Security Testing starters leave Synevyr, since Carpathian now
//! sends them only to people who hold their level. A starter is matched by a digest of what it
//! shipped with, so its text stays out of Synevyr. One a person changed, or one their workflow,
//! memory or suggestion needs, is kept as their own, and its category still gates it.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
use sha2::{Digest, Sha256};

/// Adds `synevyr_digest(text)` to `connection`: the SHA-256 of `text`, in lowercase hex.
///
/// # Errors
///
/// Fails when SQLite refuses the function.
pub(in crate::state) fn register_digest(connection: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    connection.create_scalar_function("synevyr_digest", 1, flags, |context| {
        let text = context.get::<String>(0)?;
        Ok(hex(&Sha256::digest(text.as_bytes())))
    })
}

/// `bytes` in lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len().saturating_mul(2)), |mut text, byte| {
        // Writing to a String never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Each starter that leaves, other than Blue team and Phishing triage, which `first_starters!`
/// lists, by the name and category its seeding migration gave it. Their seeding migrations no
/// longer list them, so `FLAG_MIGRATION` lists them here to flag them in a store that seeded them
/// before it ran. Listed into the tables `listing_tables!` makes.
macro_rules! seeded {
    () => {
        "
    INSERT INTO new_playbooks (name, category) VALUES
        ('Detection engineer', 'Defense'), ('Incident responder', 'Defense'),
        ('Passive recon', 'Reconnaissance'), ('Surface mapper', 'Reconnaissance'),
        ('Scan planner', 'Network Assessment'), ('Network assessor', 'Network Assessment'),
        ('Vulnerability researcher', 'Network Assessment'),
        ('Web app tester', 'Web Application Testing'),
        ('Header reviewer', 'Web Application Testing'),
        ('Scanner triage', 'Web Application Testing'),
        ('API tester', 'API Testing'), ('API spec reviewer', 'API Testing'),
        ('Cloud config reviewer', 'Configuration Review'),
        ('Server hardening reviewer', 'Configuration Review'),
        ('Infrastructure code reviewer', 'Configuration Review');
    INSERT INTO new_skills (name, category) VALUES
        ('Detection rule writing', 'Defense'), ('Incident timeline', 'Defense'),
        ('Scope check', 'Reconnaissance'), ('Public source recon', 'Reconnaissance'),
        ('Asset inventory', 'Reconnaissance'), ('Attack surface ranking', 'Reconnaissance'),
        ('Scan planning', 'Network Assessment'), ('Scan reading', 'Network Assessment'),
        ('Advisory matching', 'Network Assessment'),
        ('Web test plan', 'Web Application Testing'),
        ('HTTP header review', 'Web Application Testing'),
        ('Scanner finding triage', 'Web Application Testing'),
        ('API test plan', 'API Testing'), ('API spec review', 'API Testing'),
        ('Least privilege review', 'Configuration Review'),
        ('Hardening baseline', 'Configuration Review'),
        ('Infrastructure code review', 'Configuration Review');
"
    };
}
pub(in crate::state) use seeded;

/// Everything a person can change on the playbook in the row `playbooks` names, as one text:
/// its category, description, instructions and model, its tools in order with whether each runs
/// without asking, and its skills in order.
macro_rules! playbook_content {
    () => {
        "
    playbooks.category || char(31) || playbooks.description || char(31) || playbooks.instructions
    || char(31) || coalesce(playbooks.model, '')
    || char(30) || coalesce((SELECT group_concat(tool || ':' || preauthorized, ',' ORDER BY position)
        FROM playbook_tools WHERE playbook_tools.playbook = playbooks.name), '')
    || char(30) || coalesce((SELECT group_concat(skill, ',' ORDER BY position)
        FROM playbook_skills WHERE playbook_skills.playbook = playbooks.name), '')
"
    };
}
#[cfg(test)]
pub(in crate::state) use playbook_content;

/// Everything a person can change on the skill in the row `skills` names, as one text: its
/// category, description and text.
macro_rules! skill_content {
    () => {
        "skills.category || char(31) || skills.description || char(31) || skills.text"
    };
}
#[cfg(test)]
pub(in crate::state) use skill_content;

/// The SQL that fills the temporary table `retired` with each starter that leaves, by kind and
/// name, with the digest of its content as it shipped, after `MERGE_MIGRATION`.
macro_rules! retired_listing {
    () => {
        "
    CREATE TEMP TABLE retired (kind TEXT NOT NULL, name TEXT NOT NULL, digest TEXT NOT NULL);
    INSERT INTO retired VALUES
    ('playbook', 'Blue team', 'cae727c3148d28eab6f96c692b56a181da5c92417fc470fc7bfc3d9805b05b8e'),
    ('playbook', 'Cloud config reviewer',
     '1cba56492dd936beb53c9380c5873c05c2652d21835159f76243f75536b6b343'),
    ('playbook', 'Detection engineer',
     'a33f959f98d4ef3492a837e4cbe5c0038db4594fdccf9c84acef3d32d872942c'),
    ('playbook', 'Incident responder',
     '1e2f37cf64745f90413fe6fcf3ddc7680ddad4794c8014fe5a3e216da2ec42b6'),
    ('playbook', 'Infrastructure code reviewer',
     'ed27d37b0d0fa08bae7a026258404390688f8f561ccfd33bbb7b318d9a47d4af'),
    ('playbook', 'Passive recon',
     'a1082e6f9258e4f1fdee1136fa81ff009aedef6175465feb0cc3c7aaa58e0922'),
    ('playbook', 'Server hardening reviewer',
     'b0b1a8aca985b97a2936a75d76f6d1d0b540dca7b1b10812a4d5b51df0c0c61f'),
    ('playbook', 'Surface mapper',
     'cad92b5cf8524bb0e6cefa6d31af8ba0eb1bd3c8a12e57449e282d2be03fe402'),
    ('playbook', 'API spec reviewer',
     '00101df2efde73613161636e97d663ac059205c0a7fb32213e97e5c650cb278b'),
    ('playbook', 'API tester', '630ee2205ceb9aa99b2580eba43e10e5b387ed0a7a08a9f29545196f865354ef'),
    ('playbook', 'Header reviewer',
     'bc1d0d62df2360677c3bccdf075266376090b5ac1f860a429ff9fbbee16c04ed'),
    ('playbook', 'Network assessor',
     '58b40823302f3627f8c243f591b3edbf8d64793d8dd4908bb6acfc6c0bcaf2e8'),
    ('playbook', 'Scan planner',
     '0eb38fff33b8a8c31d60cfde9601dcc17a9184799df792ee5f06b72b77530fd5'),
    ('playbook', 'Scanner triage',
     'a4997ce6a262ff7e329bac2f1d1684c843d921ce191909198e1165c2435e0517'),
    ('playbook', 'Vulnerability researcher',
     '4dc1d716bfd9cc86199acd8718b59416aed0c42b096163775c75ca4a131ca13b'),
    ('playbook', 'Web app tester',
     '0c8e308ce9ec0acc618b72075418c551d91b94f61c853e1645ad70e8b2f12bec'),
    ('skill', 'Asset inventory', '816824cfd73e992e25c695702d005a837f1bf48a9e9862f415b5dd8705b65dae'),
    ('skill', 'Attack surface ranking',
     'edddb6f04bb414e09ba54aafc1da1e64255e5a150254d0d7389c9aaa11d1ceac'),
    ('skill', 'Detection rule writing',
     '23d34e0fdafc8d33f4111c9823ccb164dc1eb29c61a641765c17e56751e16d06'),
    ('skill', 'Hardening baseline',
     '5d843c45be93e2bbc82649c6afacc38f853dc06777c48ebc1c92c28465dee639'),
    ('skill', 'Incident timeline',
     '93429c8c5efe215a5467b72d62d49ed664b577a350ef56de3ce756d3e01b6119'),
    ('skill', 'Infrastructure code review',
     '0e5b7abd76a830897fa6df5788ce574cc0d59bc77281a7e91834bf2a8a83949a'),
    ('skill', 'Least privilege review',
     '83ce1d11d3c55acfdf01eaa2e183199d3ed6f7cdb5cfeeaf2110a1bd3e536034'),
    ('skill', 'Phishing triage', '1674c946a9db9c29a8071e3ebc241b7f0afb6759610f44fbed7ded385bb39c3a'),
    ('skill', 'Public source recon',
     '2c1103eb14a0b484e5620513248274f76b85e8bc00f69a8cab833b7ac80ef29e'),
    ('skill', 'Scope check', 'a8a7aa69119dc7aa2e5ab00c9b57c7256b48b0e9c20d7c2eed782d7b3afe473d'),
    ('skill', 'API spec review', '922cc2bdf9d91eb82003c4b6bf96692aa41977e5df39f0205f043add450fc7a9'),
    ('skill', 'API test plan', '1e43ef26644196dac5a00e3c63d7ec65b62d265919aa3ff83827e87734c0078f'),
    ('skill', 'Advisory matching',
     '2b18cfd35505b9418acaa0be37133f3a6951478b56870fbc80bf030807ab184f'),
    ('skill', 'HTTP header review',
     'b6d2472098ffc655abac7c93872e89dfff4fafd09a72b1e44009fe5715d3f104'),
    ('skill', 'Scan planning', '4b255eb904e6e3c181141e63ed18238018bb34d8d33a9722dd06723e868e979e'),
    ('skill', 'Scan reading', '90b7b90a8d7859159846a7362ac1cbe27c07ff807f4a2c17b399ff2e0a5f18a9'),
    ('skill', 'Scanner finding triage',
     'e2e5aec65cafbe1b6344f3d4c7be5c590777361590f3e3578df814fa973cdfa2'),
    ('skill', 'Web test plan', 'ccf4a7e08234527f7f95f3b818311220667343de7a786e79172fd6aa4415afea');
"
    };
}
#[cfg(test)]
pub(in crate::state) use retired_listing;

/// Deletes each starter `retired` lists whose content still has its digest and that nothing of
/// the person's needs, then unflags the ones that stay, so they're the person's own. A playbook
/// stays when a saved workflow step, a memory or a suggestion names it, and a skill stays when
/// a playbook that stayed includes it. Playbooks go first, so their skills are free to go.
macro_rules! retiring {
    () => {
        concat!(
            "
    CREATE TEMP TABLE leaving AS SELECT name FROM playbooks
    WHERE starter = 1
      AND (name, synevyr_digest(",
            playbook_content!(),
            ")) IN (SELECT name, digest FROM retired WHERE kind = 'playbook')
      AND name NOT IN (SELECT playbook FROM workflow_steps WHERE playbook IS NOT NULL)
      AND name NOT IN (SELECT playbook FROM memories)
      AND name NOT IN (SELECT playbook FROM suggestions);
    DELETE FROM playbooks WHERE name IN (SELECT name FROM leaving);
    DROP TABLE leaving;
    UPDATE playbooks SET starter = 0
    WHERE starter = 1 AND name IN (SELECT name FROM retired WHERE kind = 'playbook');
    DELETE FROM skills
    WHERE starter = 1
      AND (name, synevyr_digest(",
            skill_content!(),
            ")) IN (SELECT name, digest FROM retired WHERE kind = 'skill')
      AND name NOT IN (SELECT skill FROM playbook_skills);
    UPDATE skills SET starter = 0
    WHERE starter = 1 AND name IN (SELECT name FROM retired WHERE kind = 'skill');
    DROP TABLE retired;
"
        )
    };
}
#[cfg(test)]
pub(in crate::state) use retiring;

/// Migration 25: [`retiring!`] over [`retired_listing!`].
pub(in crate::state) const MIGRATION: &str = concat!(retired_listing!(), retiring!());
