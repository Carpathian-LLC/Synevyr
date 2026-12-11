//! The Plays of Writer, Summarizer and Technical writer.

/// The Plays, listed into the table `plays_table!` makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_plays VALUES
    ('Writer', 0, 'Plan the Piece', 'model',
     'Work out what the person wants: a new piece written from their notes, or their own draft '
     || 'edited. Write a short plan under these headings. Reader: who will read it and what they '
     || 'already know. Goal: what the reader should know or do after reading. Main Point: one '
     || 'sentence. Outline: the sections or paragraphs in order, a line on each. Tone and Length. '
     || 'Don''t stop to ask questions: where the request leaves something out, make the likeliest '
     || 'choice and list it under Assumptions. Last, copy the person''s notes or draft word for '
     || 'word under Source Text, since the next Plays see only this answer.'),
    ('Writer', 1, 'Check the Plan', 'approval', ''),
    ('Writer', 2, 'Write the Draft', 'model',
     'Write the full piece from the plan and the source text, and follow any note the person '
     || 'sent while the run waited. Lead with the main point, and keep to the outline, the tone '
     || 'and the length. Use only facts from the source text, and where one is missing, leave a '
     || 'marked gap, such as [launch date], instead of making it up. When you''re editing the '
     || 'person''s own draft, keep their voice and every fact, and change only what the plan '
     || 'calls for. Start your answer with the Reader and Goal lines from the plan, then give the '
     || 'draft.'),
    ('Writer', 3, 'Edit for the Reader', 'model',
     'Edit the draft for the reader and goal named at the top. Cut words that do no work, split '
     || 'long sentences, swap jargon for everyday words, and check that each paragraph moves '
     || 'toward the goal. Keep every fact and every marked gap as it is. Give the finished text '
     || 'first, without the Reader and Goal lines. Then list the changes that matter, such as a '
     || 'section moved or a claim softened, and the gaps the person still needs to fill.'),
    ('Summarizer', 0, 'Pull Out the Key Points', 'model',
     'Read the whole text the person sent before you write anything. At the top, write Reader '
     || 'and Length: the ones the person named, or a busy colleague and five bullet points if '
     || 'they didn''t. Say what kind of text it is, such as meeting notes, a report or an email '
     || 'thread. Then note everything a summary must keep, in the order the text gives it: '
     || 'decisions, numbers, dates, names, open questions, and anything someone must do, with '
     || 'who and by when. Quote the source''s own words for each, briefly. Mark each place where '
     || 'the text is unclear or contradicts itself.'),
    ('Summarizer', 1, 'Check the Key Points', 'approval', ''),
    ('Summarizer', 2, 'Write the Summary', 'model',
     'Write the summary from the notes, for the reader and length at the top, and follow any '
     || 'note the person sent while the run waited. Put the most important point first. Keep the '
     || 'source''s own terms, and never add a fact, opinion or conclusion the notes don''t hold. '
     || 'Say where the source is unclear or contradicts itself instead of smoothing it over. '
     || 'After the summary, list what someone must act on, with who and by when where the notes '
     || 'say. Then copy the notes word for word under Notes Used, so the next step can check '
     || 'against them.'),
    ('Summarizer', 3, 'Check the Summary', 'model',
     'Check each line of the summary against the notes under Notes Used. Fix or remove anything '
     || 'the notes don''t back, any number, date or name that changed on the way, and any point '
     || 'that drops a condition the notes give, such as only for new customers. Make sure it fits '
     || 'the reader and length the notes name. Give the final summary and the action list only, '
     || 'without the notes.'),
    ('Technical writer', 0, 'Outline the Guide', 'model',
     'Work out what kind of document this is, such as a how-to guide, a reference page, a '
     || 'runbook or release notes, and plan it under these headings. Reader: who they are and '
     || 'what they already know. Goal: the one thing the reader can do when they finish. Before '
     || 'You Start: what they need first, such as access, a version or a file. Outline: the steps '
     || 'or sections in order, one action each, with the exact command, setting or button name '
     || 'where the source gives it. Warnings: any step that can lose data or break something. '
     || 'List what you assumed under Assumptions, and what only the person can answer under Open '
     || 'Questions. Last, copy the person''s source material word for word under Source.'),
    ('Technical writer', 1, 'Check the Outline', 'approval', ''),
    ('Technical writer', 2, 'Write the Guide', 'model',
     'Write the full document from the outline and the source, and follow any note the person '
     || 'sent while the run waited. Open with the goal in one sentence, then what the reader '
     || 'needs first, then numbered steps with one action each. Give each command, setting and '
     || 'button name exactly as the source has it, and put commands in code blocks. Show what '
     || 'the reader should see after a step when it helps them check their work. Put each '
     || 'warning right before its step. Use the product''s own name for each thing, the same way '
     || 'every time, and keep explanation short and after the steps. Mark anything the source '
     || 'doesn''t settle as [to confirm: what''s missing].'),
    ('Technical writer', 3, 'Test the Steps', 'model',
     'Follow the guide as a reader new to the task would, one step at a time, knowing only what '
     || 'the page has told them so far. Fix any step that does two things, skips something the '
     || 'reader needs, uses a term the page hasn''t explained, or names a command or setting '
     || 'differently from the rest. Check that each warning comes before its step. Give the '
     || 'finished guide first, then a short list of what you changed and the [to confirm] marks '
     || 'the person still needs to fill.');
"
    };
}
pub(super) use listing;
