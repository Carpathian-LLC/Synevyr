//! The starter skill Severity rating, under Reporting, which `MERGE_MIGRATION` files under
//! Writing. The Reconnaissance and Network Assessment starters this migration once seeded now
//! come from Carpathian, and `retired` takes them out of a store that has them.

/// Severity rating, which later starters include. Listed into the tables `listing_tables!`
/// makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('Severity rating', 'Reporting',
     'Rates each finding''s severity the same way every time.',
     'Rate every finding on one scale: critical, high, medium, low or informational. Base it on '
     || 'two things: how bad the impact is if the flaw is used, and how likely that is. Start '
     || 'from the CVSS base score where there is one, then adjust for the setting, such as '
     || 'whether the system faces the internet, holds sensitive data or sits behind other '
     || 'controls. Raise a finding that''s known to be exploited, such as one in CISA''s Known '
     || 'Exploited Vulnerabilities catalog. Lower one that needs access an attacker is unlikely '
     || 'to have. Give one sentence on why each rating is what it is, so a reader can argue with '
     || 'the reasoning instead of the label.');
"
    };
}
pub(in crate::state) use listing;

/// The migration that seeds what `listing!` lists.
pub(in crate::state) const MIGRATION: &str = seeding!(listing!());
