//! A starter skill on handing side tasks to helpers, filed under Planning, which no level
//! gates. A model step of a run can start a helper with `run_start_helper`, and the skill says
//! when that's worth it and how to write the task. It's seeded only where its name is free,
//! since one saved under that name is the person's own or came from Carpathian, and flagged as
//! a starter, as `everyday` seeds its skills.

#[cfg(test)]
mod tests;

/// The migration.
pub(in crate::state) const MIGRATION: &str = "
    INSERT INTO skills (name, category, description, text, updated_at, starter)
        SELECT 'Handing off tasks', 'Planning',
               'Hands side tasks to helpers in a run, so the main work stays clear.',
               'In a run, you can hand a task to a helper with run_start_helper. A helper is '
               || 'another model that works on the task alone, with the same tools, and sends '
               || 'back its answer. Hand off a side task whose steps you don''t need to see, such '
               || 'as a long search, reading many pages, or checking a list of items one by one. '
               || 'Keep the main task and its decisions yourself. The helper starts with nothing '
               || 'but the task, so write it out in full: what to do, what you already know, '
               || 'where to look, and what the answer should hold. Check each answer before you '
               || 'use it. A helper can''t start helpers of its own. It''s finished when each side '
               || 'task''s answer is back and you''ve used it in the main work.',
               CAST(strftime('%s', 'now') AS INTEGER), 1
        WHERE 'Handing off tasks' NOT IN (SELECT name FROM skills);
";
