//! The starter skill Finding write-up, under Reporting, which `MERGE_MIGRATION` files under
//! Writing. The Web Application Testing and API Testing starters this migration once seeded now
//! come from Carpathian, and `retired` takes them out of a store that has them.

/// Finding write-up, which a Reporting starter includes. Listed into the tables
/// `listing_tables!` makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('Finding write-up', 'Reporting',
     'Writes a security finding a developer can reproduce and fix.',
     'Give each finding a title that names the flaw and where it is, such as Stored cross-site '
     || 'scripting in the profile name field. Then give the severity with one line on why, the '
     || 'affected addresses or components, a short description, the steps to reproduce with the '
     || 'exact requests, the evidence, the impact in terms the owner cares about, and the fix. '
     || 'Write the steps so someone who wasn''t there can follow them. Remove or mask secrets, '
     || 'tokens and personal data in the evidence. Recommend a fix at the cause, such as '
     || 'encoding output, not only at the symptom, and add a short-term workaround when the fix '
     || 'takes time. Link references, such as the CWE ID and the OWASP page.');
"
    };
}
pub(in crate::state) use listing;

/// The migration that seeds what `listing!` lists.
pub(in crate::state) const MIGRATION: &str = seeding!(listing!());
