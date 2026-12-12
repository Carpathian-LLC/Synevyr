//! A starter playbook that improves its workspace from what the workspace's runs show, filed
//! under Planning, which no level gates. Its Plays read the recent runs, plan a small fix for
//! each problem at its source, wait for the person's OK, make the fixes with the playbook,
//! skill and memory tools, and write up what changed. It's seeded only where its name is free,
//! since one saved under that name is the person's own, and flagged as a starter, with its
//! tools and Plays.

#[cfg(test)]
mod tests;

/// The migration.
pub(in crate::state) const MIGRATION: &str = "
    CREATE TEMP TABLE improver AS
        SELECT 'Self-improvement' AS name
        WHERE 'Self-improvement' NOT IN (SELECT name FROM playbooks);
    INSERT INTO playbooks
        (name, category, description, instructions, model, updated_at, starter)
        SELECT name, 'Planning',
               'Reads this workspace''s past runs and fixes the playbooks, skills and memories '
               || 'behind what went wrong.',
               'You improve this workspace from what its runs show. runs_list and '
               || 'runs_read_output read the runs. playbook_read and playbook_edit reach the '
               || 'playbooks, skill_read, skill_edit and skill_create the skills, and '
               || 'memory_search, memory_edit and memory_save the memories. Fix each problem '
               || 'where it starts, such as an unclear line in a Play, a skill that is out of '
               || 'date or a memory that is wrong, and change only what a run shows needs '
               || 'changing. Keep each change small and the rest of the text as it was. When '
               || 'there are many runs to compare, count and sort them in code with code_run. A '
               || 'playbook in the Playbook Library or a skill from Carpathian can''t be changed, '
               || 'so note what you would change and move on.',
               NULL, CAST(strftime('%s', 'now') AS INTEGER), 1
        FROM improver;
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
        SELECT improver.name, tools.column1, tools.column2, 0
        FROM improver, (VALUES
            (0, 'runs.list'), (1, 'runs.read_output'), (2, 'playbook.list'),
            (3, 'playbook.read'), (4, 'playbook.edit'), (5, 'skill.list'), (6, 'skill.read'),
            (7, 'skill.edit'), (8, 'skill.create'), (9, 'memory.search'), (10, 'memory.edit'),
            (11, 'memory.save'), (12, 'code.run')) AS tools;
    INSERT INTO plays (playbook, position, name, kind, instructions)
        SELECT improver.name, plays.column1, plays.column2, plays.column3, plays.column4
        FROM improver, (VALUES
        (0, 'Read the Runs', 'model',
         'Find what went wrong in this workspace''s recent runs. List them with runs_list, then '
         || 'read each one that failed or was stopped, and any that took many steps, with '
         || 'runs_read_output. When the person named a run, a playbook or a problem, start '
         || 'there. For each problem, write down the run, the step, what happened, and the Play '
         || 'instruction, skill or memory that led to it. Read that playbook with playbook_read, '
         || 'that skill with skill_read, or search the memories with memory_search, to be sure. '
         || 'Don''t stop to ask questions: list any choice you made about which runs to read '
         || 'under Assumptions. This is finished when every problem you found is listed with its '
         || 'cause.'),
        (1, 'Plan the Fixes', 'model',
         'Turn each cause into one small fix. For each, name what to change, such as a '
         || 'playbook and its Play, a skill or a memory, write the new text in full, and say '
         || 'which runs show it''s needed. Leave out any fix no run points to. Put first the '
         || 'fixes that would have saved the most runs. Copy the list of problems under '
         || 'Problems, since the next Plays see only this answer. This is finished when every '
         || 'problem has a fix or a line saying why it has none.'),
        (2, 'Check the Plan', 'approval', ''),
        (3, 'Make the Fixes', 'model',
         'Work through the plan, and follow any note the person sent while the run waited. '
         || 'Read each playbook, skill or memory again before you change it, then change it '
         || 'with playbook_edit, skill_edit or memory_edit. When what was missing is know-how '
         || 'or a fact, add it with skill_create or memory_save. Keep the parts that worked as '
         || 'they were. When a change is refused, note why and go on to the next. This is '
         || 'finished when each fix is made, or noted as not made with the reason.'),
        (4, 'Write Up the Changes', 'model',
         'Write a short report for the person. List each change: where it was made, what it '
         || 'says now, and the run that showed it was needed. Then list what wasn''t changed and '
         || 'why. End with what to watch in the next runs to tell whether the changes helped. '
         || 'This is finished when the report covers every fix in the plan.')) AS plays;
    DROP TABLE improver;
";
