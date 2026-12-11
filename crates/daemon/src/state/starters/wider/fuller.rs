//! The closing lines the migration adds to older starter skills that said how to do the work
//! but not what finished work looks like.

/// The SQL that makes the temporary table `fuller` and lists each skill's closing line in it.
macro_rules! listing {
    () => {
        "
    CREATE TEMP TABLE fuller (name TEXT, line TEXT);
    INSERT INTO fuller VALUES
    ('Proofreading',
     'If the text has no errors, say so in one line instead of listing nothing. It''s finished '
     || 'when every error is fixed, every change bigger than a comma is listed, and the '
     || 'writer''s voice is unchanged.'),
    ('Pros and cons',
     'Give it as a table with one column per option when there are three or more, so the points '
     || 'line up. It''s finished when every option is judged on the same points and the closing '
     || 'pick names the goal it serves.'),
    ('Plain-language rewrite',
     'Aim for sentences under about 20 words and paragraphs of three or four sentences. It''s '
     || 'finished when a reader new to the subject could explain the text back, and every fact '
     || 'matches the original.'),
    ('Meeting minutes',
     'Keep the minutes to one page for a meeting under an hour. They''re finished when every '
     || 'decision and action in the notes appears once, and each action has an owner and a date '
     || 'or not set.'),
    ('Email reply',
     'It''s finished when every question in the email has an answer or a stated reason it '
     || 'can''t be answered yet, and the reader knows what happens next.'),
    ('Status update',
     'Keep the whole update short enough to read in under a minute. It''s finished when a reader '
     || 'who stops after the first lines knows where the work stands, what comes next and what '
     || 'you need from them.'),
    ('Decision record',
     'Use the headings Context, Options, Decision and Consequences so every record reads the '
     || 'same. It''s finished when someone who wasn''t there can tell what was chosen, what was '
     || 'turned down, and why.'),
    ('Summary writing',
     'Lead with the point a busy reader needs, and use a short list only when the source holds '
     || 'separate items. It''s finished when someone who reads only the summary would reach the '
     || 'same conclusions as someone who read the source.');
"
    };
}
pub(in crate::state::starters) use listing;
