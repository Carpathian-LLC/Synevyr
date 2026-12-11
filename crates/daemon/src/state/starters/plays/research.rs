//! The Plays of Researcher, Fact checker and Comparison analyst.

/// The Plays, listed into the table `plays_table!` makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_plays VALUES
    ('Researcher', 0, 'Plan the Search', 'model',
     'Turn the person''s question into a research plan. Copy the question word for word under '
     || 'Question. Split it into the smaller questions a full answer needs, and for each one, '
     || 'name the kind of source most likely to settle it, such as an official site, a standards '
     || 'body, a study or a dataset, with the pages or search terms to start from. Check today''s '
     || 'date when timing matters, and say which years the answer should cover. Don''t stop to '
     || 'ask questions: list any choice you made about scope, place or dates under Assumptions.'),
    ('Researcher', 1, 'Check the Plan', 'approval', ''),
    ('Researcher', 2, 'Read the Sources', 'model',
     'Work through the plan, and follow any note the person sent while the run waited. For each '
     || 'smaller question, fetch the sources, primary ones first, and read the page itself, not '
     || 'only a search result. For each source, note its address, who published it and when, and '
     || 'quote the passages that bear on the question. Note where sources disagree, which one '
     || 'you''d trust more and why. Say plainly when you found nothing for a question. Keep the '
     || 'Question line at the top of your answer. Don''t write the answer yet: this step is the '
     || 'notes.'),
    ('Researcher', 3, 'Write the Answer', 'model',
     'Answer the question at the top from the notes, and only the notes. Open with the direct '
     || 'answer in two or three sentences, then give the detail, one short section for each '
     || 'smaller question. Put the source address right after each claim it backs. Use the '
     || 'calculator for any figure you work out. Say where the sources disagree or are thin, and '
     || 'how sure you are. End with a Sources list giving each title, publisher, date and '
     || 'address.'),
    ('Fact checker', 0, 'Break Into Claims', 'model',
     'Split what the person sent into the separate statements a source could confirm or refute, '
     || 'such as numbers, dates, names, versions, quotes and causes. Write each as one numbered '
     || 'sentence that makes sense on its own. For a longer text, such as an article or a report, '
     || 'leave out opinion and what only the writer could know, such as what they saw on their own '
     || 'systems, and list those under Not Checkable with a line on why. Mark the statements where '
     || 'timing matters. Last, copy what the person sent word for word under Text Checked, since '
     || 'the next Plays see only this answer.'),
    ('Fact checker', 1, 'Check the Claim List', 'approval', ''),
    ('Fact checker', 2, 'Find the Evidence', 'model',
     'Check each numbered statement, and follow any note the person sent while the run waited, '
     || 'such as a statement to drop or a source to use. Fetch the primary source where you can, '
     || 'such as the original study, dataset, law, vendor notice or statement, and check today''s '
     || 'date where timing matters. For each statement, give the source''s address and date, and '
     || 'quote the passage that decides it, or say you found nothing either way. Don''t give '
     || 'verdicts yet. Keep the Not Checkable list and the Text Checked section at the end of '
     || 'your answer, as they were.'),
    ('Fact checker', 3, 'Give the Verdicts', 'model',
     'Give each numbered statement a verdict of supported, partly supported, unsupported or '
     || 'can''t tell, with the quoted passage and the source address that decide it. Say when a '
     || 'statement was true once but has changed since. Then give a one-line verdict on the '
     || 'whole. When the text checked is longer than a claim or two, follow the verdicts with the '
     || 'text in full: fix each statement the evidence shows is wrong, mark each fix in [square '
     || 'brackets], and leave everything else exactly as it was. End with the Not Checkable list.'),
    ('Comparison analyst', 0, 'Set the Criteria', 'model',
     'Set up the comparison before gathering any facts, under these headings. Decision: what is '
     || 'being chosen, and what for. Options: each one named exactly, with its maker and the '
     || 'edition or plan to compare. Criteria: the points to judge on, such as cost, features, '
     || 'support and risk, each with a weight, the weights adding up to 100, and a line on how '
     || 'you''ll score it. Must-Haves: anything that rules an option out on its own. Don''t stop '
     || 'to ask questions: where the request doesn''t say, pick the likeliest options, criteria '
     || 'and weights for this kind of choice, and list them under Assumptions. Give today''s '
     || 'date.'),
    ('Comparison analyst', 1, 'Check the Criteria', 'approval', ''),
    ('Comparison analyst', 2, 'Gather the Facts', 'model',
     'Follow any note the person sent while the run waited, then gather the facts for each '
     || 'option on each criterion. Start with the option''s own documentation, pricing page or '
     || 'changelog, and add an independent source where one exists. Give each fact its source '
     || 'address and the date you read it. Mark a fact you couldn''t confirm as unconfirmed '
     || 'instead of guessing, and say when a must-have rules an option out. Keep the Decision, '
     || 'the Criteria and their weights at the top of your answer, since the next step scores '
     || 'from them.'),
    ('Comparison analyst', 3, 'Score and Recommend', 'model',
     'Lay the options out in a table, one row per criterion and one column per option, with the '
     || 'key fact and a score from 1 to 5 in each cell. Use the calculator for the weighted totals '
     || 'and for any cost over time, such as three years of fees, and put the totals in the last '
     || 'row. Under the table, say which option fits best and why in a few sentences, and name '
     || 'the case where another option would win. List what you couldn''t confirm, and give the '
     || 'date the facts were gathered, since prices and features change.');
"
    };
}
pub(super) use listing;
