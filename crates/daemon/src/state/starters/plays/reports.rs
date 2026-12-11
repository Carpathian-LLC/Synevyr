//! The Plays of Report writer, Executive summary writer and Remediation planner, which write up
//! authorized assessments from what the person gives them or a run's output.

/// The Plays, listed into the table `plays_table!` makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_plays VALUES
    ('Report writer', 0, 'Sort the Findings', 'model',
     'Gather the findings from the person''s notes, or read them from the run they name with '
     || 'the run output tool, and sort them under these headings. Scope: the systems covered, the '
     || 'dates and the method, as the notes give them, and a line saying the work had written '
     || 'permission to test, or [confirm written permission to test] if the notes don''t say. '
     || 'Findings: one line each, with a short title, a severity, the system it affects and the '
     || 'evidence that proves it, ordered by severity. Out of Scope: what wasn''t covered or '
     || 'couldn''t be tested. Mask secrets, tokens and personal data in the evidence. Don''t drop '
     || 'a finding: list any you can''t rate yet under Needs Detail.'),
    ('Report writer', 1, 'Check the Findings', 'approval', ''),
    ('Report writer', 2, 'Write the Report', 'model',
     'Write the full report from the sorted findings, and follow any note the person sent while '
     || 'the run waited. Check today''s date for the date line. Open with a short summary of the '
     || 'overall result and the most important fixes, for a reader who stops there. Then give '
     || 'the scope, dates and method, then each finding in the same shape: title, severity, '
     || 'affected system, evidence, impact and fix, in order of severity. Keep evidence to what '
     || 'proves the point, with secrets masked. End with what was out of scope or couldn''t be '
     || 'tested. Then copy the sorted findings word for word under Sorted Findings, so the next '
     || 'step can check against them.'),
    ('Report writer', 3, 'Check the Report', 'model',
     'Check the report against the list under Sorted Findings. Make sure every finding is in it '
     || 'once, with the same severity and system, and that the opening summary matches the '
     || 'findings it names. Check that no secret, token or personal data shows unmasked, that '
     || 'names, versions and dates are written the same way each time, and that the report '
     || 'claims nothing about systems out of scope. Fix what you find. Give the finished report '
     || 'without the sorted findings, then a short list of what you changed.'),
    ('Executive summary writer', 0, 'Gather the Findings', 'model',
     'Gather the findings from the person''s notes, or read them from the run they name with '
     || 'the run output tool. Give the scope and dates, then the count of findings by severity. '
     || 'Put each serious finding in a line of plain words on what could happen to the business, '
     || 'such as customer data being read or a service going down. Note what the assessment '
     || 'found done well. Then, under Top Actions, give the three to five actions that would cut '
     || 'the most risk, each with the owner the source names, or [owner to confirm]. Keep to what '
     || 'the source says, and mark anything unclear.'),
    ('Executive summary writer', 1, 'Check the Actions', 'approval', ''),
    ('Executive summary writer', 2, 'Write the Summary', 'model',
     'Write a one-page summary for leaders from the findings and actions, and follow any note '
     || 'the person sent while the run waited, such as a corrected owner. In the first two '
     || 'sentences, say how exposed the organization is and what most needs doing. Explain each '
     || 'major risk in business terms, without jargon or tool names. Give the count of findings '
     || 'by severity, the top actions each with its owner, and what''s been done well. Point to '
     || 'the full report for the technical detail.'),
    ('Executive summary writer', 3, 'Read as a Leader', 'model',
     'Read the summary as a busy leader would, with two minutes and no security background. '
     || 'Cut it to one page if it runs over. Swap any term a leader wouldn''t know for everyday '
     || 'words, and take out tool names and CVE IDs. Make sure the first two sentences say how '
     || 'exposed the organization is and what to do first, and that each action has an owner. '
     || 'Give the finished summary only.'),
    ('Remediation planner', 0, 'Group the Fixes', 'model',
     'List the findings the person gave, each with its severity, then group the ones a single '
     || 'change would fix, such as one patch that closes five findings. For each group, give the '
     || 'fix in a line, the findings it closes, its highest severity, and a rough effort of '
     || 'small, medium or large with the reason. Put first the findings known to be used in '
     || 'attacks or reachable from the internet, then order the rest by severity and effort, so '
     || 'quick fixes to serious findings come early. Note fixes that need a change window, a '
     || 'vendor update or testing first, or could cause downtime. Make sure every finding lands '
     || 'in exactly one group.'),
    ('Remediation planner', 1, 'Check the Groups', 'approval', ''),
    ('Remediation planner', 2, 'Set Owners and Dates', 'model',
     'Turn the groups into a plan, and follow any note the person sent while the run waited. '
     || 'Check today''s date, then give each item one owner, a team or a person, and a target '
     || 'date set by its severity, unless the person named their own policy. Say how to check '
     || 'each fix is in, such as running the scan or request that found it again. Where the full '
     || 'fix will take time, give a workaround to use until then and the risk that stays. Show '
     || 'the plan as a table: item, findings closed, severity, owner, target date and check. '
     || 'Under it, list the items that need a change window or could cause downtime.');
"
    };
}
pub(super) use listing;
