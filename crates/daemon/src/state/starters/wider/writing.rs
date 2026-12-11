//! The new Writing skills: emails, meetings, reports, slides, job applications and plain
//! reference pages.

/// The skills, listed into `new_skills`.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('New email', 'Writing', 'Writes a clear first email that says what it wants up front.',
     'Put the reason for writing and what you want from the reader in the first two sentences, '
     || 'such as I''m asking you to approve the March budget by Friday. Write a subject line that '
     || 'says the same in a few words, so the reader can act on it from the inbox. Give only the '
     || 'background the reader needs to answer, and give dates, amounts and links exactly. Make '
     || 'one request per email where you can, and number them when there are several. Match how '
     || 'formal the person usually is with this reader. Mark anything the person still has to '
     || 'fill in, such as [attach the quote]. It''s finished when a reader who sees only the '
     || 'subject and the first two lines knows what''s asked and by when.'),
    ('Follow-up email', 'Writing',
     'Nudges someone about an earlier message without sounding pushy.',
     'Name the earlier message by its date or subject in the first line, so the reader can find '
     || 'it, and restate what you need in one sentence. Make it easy to answer: offer a yes or no '
     || 'choice, a short list of times, or a draft they can approve. Give a new reason or a '
     || 'deadline only if there is one. Don''t apologize for following up or blame the reader for '
     || 'not answering. Keep it under about 80 words, since a short note is quicker to answer. On '
     || 'a second or third follow-up, offer another person to ask or a way to close the thread. '
     || 'It''s finished when the reader can answer in one line without opening the earlier email.'),
    ('Polite decline', 'Writing',
     'Says no to a request kindly and clearly, without leaving false hope.',
     'Say no in the first or second sentence, in plain words, such as I can''t take this on this '
     || 'month. Give a short, true reason when it helps, and don''t over-explain or invent one. '
     || 'Offer something instead, such as a later date, a smaller part or someone else to ask, '
     || 'only when the person means to follow through. Leave out maybe and let''s see when the '
     || 'answer is no, since they invite the same request again. Keep the tone warm and the email '
     || 'short. It''s finished when the reader knows the answer is no, what is on offer instead, '
     || 'if anything, and that the relationship is fine.'),
    ('Meeting agenda', 'Writing',
     'Plans a meeting agenda with a goal, timed topics and an owner for each.',
     'Start with the meeting''s goal in one sentence, such as Decide which vendor gets the '
     || 'contract, so everyone knows what done looks like. List the topics in the order they''ll '
     || 'be taken, each with the person who leads it, the minutes it gets, and whether it needs a '
     || 'decision, input or only an update. Put decisions early, while people are fresh. Add what '
     || 'to read or bring beforehand, with links. Leave a few minutes at the end to agree on next '
     || 'steps, and move updates that need no discussion into a note sent ahead. It''s finished '
     || 'when each topic has an owner, a time and an outcome, and the times fit the slot.'),
    ('Meeting recap email', 'Writing',
     'Sends a short recap after a meeting: decisions, actions and the next date.',
     'Open with the meeting''s name and date, then the decisions made, each in one line. List '
     || 'the actions next, each with one owner and a due date, written as tasks, such as Lee sends '
     || 'the revised quote by May 9. Add open questions and who will follow up on each. Leave the '
     || 'discussion out unless a reader needs the reason behind a decision. Write not set where '
     || 'the notes give no owner or date. End with the next meeting''s date, if there is one. Keep '
     || 'it short enough to read on a phone. It''s finished when someone who missed the meeting '
     || 'knows what changed and what they need to do.'),
    ('Tone change', 'Writing',
     'Rewrites text to sound warmer, firmer or more formal without changing what it says.',
     'Ask which tone is wanted and who will read it, unless the person said. Keep every fact, '
     || 'request and date as it was, and change only word choice, sentence length and how '
     || 'directly things are said. For warmer, add a plain thanks where it fits and turn blunt '
     || 'commands into requests. For firmer, cut hedges such as just, maybe and I think, and state '
     || 'the request and its deadline outright. For more formal, drop slang and use full '
     || 'sentences. Don''t add flattery or apologies the writer didn''t mean. Give the rewrite, '
     || 'then one line on what changed. It''s finished when the text reads in the new tone and '
     || 'every point from the original is still there.'),
    ('Cutting to length', 'Writing',
     'Shortens text to a set length while keeping its main points.',
     'Ask for the target length, unless the person gave one, and land within about five percent '
     || 'of it. Find the main point and the points that hold it up, and cut around them. Cut in '
     || 'this order: repeated ideas, filler and slow openings, long examples, background the '
     || 'reader already knows, then the lesser points. Shorten wordy phrases, such as due to the '
     || 'fact that to because. Keep names, numbers, dates and requests exactly as they were, and '
     || 'never change the meaning to save words. Give the word count of the result. It''s '
     || 'finished when the text is at the target length and a reader still gets every main point.'),
    ('Headlines and titles', 'Writing',
     'Writes headlines, titles and subject lines that say what the piece delivers.',
     'Read the whole piece first, and name the one point most useful to its reader. Write titles '
     || 'that say that point plainly, in words the reader would search for, such as How to cut '
     || 'cloud costs by a third, rather than a clever phrase that hides the topic. Put the key '
     || 'words near the start, since many places cut titles short. Keep web titles under about 60 '
     || 'characters and email subjects under about 50. Don''t promise what the piece doesn''t '
     || 'deliver. Offer five options in different styles, such as a statement, a question and a '
     || 'number, and say which fits best. It''s finished when each option is accurate, short and '
     || 'clear without the piece beside it.'),
    ('Draft feedback', 'Writing',
     'Gives a writer clear feedback on a draft, the most useful points first.',
     'Ask what the draft is for, who will read it and what kind of feedback the writer wants, '
     || 'such as big picture or line edits. Start with whether the draft does its job for that '
     || 'reader, and name what works so the writer keeps it. Then give the few changes that would '
     || 'help most, biggest first, such as a buried main point, a missing step or a section that '
     || 'could go. For each, point to the place, say where a reader would struggle and suggest a '
     || 'fix. Keep line edits apart, after the big points. Comment on the writing, never the '
     || 'writer. It''s finished when the writer knows the top three changes to make and where.'),
    ('Report structure', 'Writing',
     'Lays out a report so readers find the answer first and the detail after.',
     'Ask who reads the report and what they need to decide or do with it. Put the answer up '
     || 'front: the findings and any recommendation in a few lines. Then order the sections by '
     || 'what the reader needs next, usually the findings, the evidence for each, the method and '
     || 'its limits, then appendices. Give each section a heading that states its point, such as '
     || 'Costs rose 12 percent in the third quarter, not only Costs. Put each table or chart next '
     || 'to the text about it. Keep the method short, enough for a reader to trust the results. '
     || 'It''s finished when the outline shows every section with its heading, the point it makes '
     || 'and the evidence it uses.'),
    ('Key findings', 'Writing',
     'Pulls the few findings that matter out of research, data or notes.',
     'Read all the material before picking anything. A finding is a fact and what it means, '
     || 'such as Returns doubled after the packaging change, which points to damage in transit. '
     || 'Choose the three to five findings that would change what the reader decides or does, and '
     || 'leave the rest for an appendix. Back each with a number or a source, and say how strong '
     || 'the evidence is. Put the finding with the biggest effect first, and say when one goes '
     || 'against what people expected. Keep what the material shows apart from what you infer. '
     || 'It''s finished when each finding is one or two sentences, backed by evidence and tied to '
     || 'a choice the reader faces.'),
    ('Slide outline', 'Writing',
     'Plans a slide deck from a document or notes, one message per slide.',
     'Ask how long the talk is and who it''s for, and plan about one slide for every one or two '
     || 'minutes. Give each slide a title that states its message as a full sentence, such as '
     || 'Support tickets fell by half after the new guide, then two or three supporting points or '
     || 'a suggested chart. Order the slides as a story: the problem, what was found, what it '
     || 'means and what to do. Open with the main message and close with the request or next '
     || 'step. Move detail that doesn''t fit into speaker notes or an appendix slide. It''s '
     || 'finished when reading only the slide titles, in order, tells the whole story.'),
    ('Cover letter', 'Writing',
     'Writes a cover letter that ties the person''s experience to the job.',
     'Read the job posting and the person''s resume first, and pick the two or three needs the '
     || 'posting stresses most. Open with the job title and one line on why the person fits. '
     || 'Give one short paragraph per need, each with an example from their work and its result, '
     || 'such as cut invoice errors by 30 percent. Use the posting''s words for skills the person '
     || 'has. Never claim experience, titles or numbers the person hasn''t given: mark a gap for '
     || 'them to fill, such as [add your team size]. Keep it under a page, about 300 words, and '
     || 'close by asking for an interview. It''s finished when each paragraph links something the '
     || 'job needs to something the person has done.'),
    ('Resume bullets', 'Writing',
     'Turns job duties into short resume lines that show results.',
     'Start each line with a strong verb, such as led, built, cut or grew, in the past tense for '
     || 'past jobs and the present for the current one. Say what the person did and what came of '
     || 'it, with a number where they have one, such as Cut month-end close from 10 days to 6. '
     || 'Ask for numbers when they aren''t given, and mark a missing one instead of making it up. '
     || 'Keep each line under two lines of text, and drop duties anyone in the role would have. '
     || 'Put the lines that match the job they want first. It''s finished when each line shows an '
     || 'action and a result, and none claims anything the person didn''t say.'),
    ('FAQ writing', 'Writing',
     'Writes the questions people ask about a topic, each with a direct answer.',
     'Write each question the way people would type it, such as How do I reset my password, '
     || 'not Password reset procedure. Take them from support tickets, emails or the source text '
     || 'when the person has them, and put the most asked first. Answer in the first sentence, '
     || 'then add the detail or steps. Keep each answer to a short paragraph, and link to the '
     || 'full guide for longer topics. Group the questions under a few plain headings when there '
     || 'are more than about ten. Flag any question the source doesn''t answer. It''s finished '
     || 'when each question has a direct answer a reader could act on without asking again.'),
    ('Customer reply', 'Writing',
     'Answers a customer with the fix or the next step, in a friendly tone.',
     'Read the whole message and any history first, and find what the customer needs, which may '
     || 'differ from what they asked. Acknowledge the problem in one line, then give the answer or '
     || 'the fix, with exact steps. When it can''t be solved now, say what happens next, who does '
     || 'it and when they''ll hear back. Use their name and plain words, with no internal terms or '
     || 'ticket codes. Never promise a refund, credit or date the person hasn''t approved: mark it '
     || 'for them to confirm. Stay calm and kind with an angry customer, and don''t argue about '
     || 'fault. It''s finished when the customer knows exactly what to do or what happens next.'),
    ('Glossary', 'Writing', 'Builds a list of terms with short, plain definitions.',
     'Pull out the terms a newcomer would trip on: jargon, acronyms, product names and words '
     || 'used in a special sense. Define each in one or two plain sentences, without the term '
     || 'itself or other jargon, and add a short example when it helps. Spell out each acronym. '
     || 'Give the meaning the source uses, and note when it differs from the everyday one. Sort '
     || 'the terms from A to Z, and point between related ones, such as see also invoice. Leave '
     || 'out words most readers know. It''s finished when every term has a definition a newcomer '
     || 'could understand on its own.');
"
    };
}
pub(in crate::state::starters) use listing;
