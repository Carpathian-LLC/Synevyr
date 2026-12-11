//! The rewrites of the skills `wider` seeded.

/// The SQL that lists each rewrite into `rewritten_skills`.
macro_rules! rewrites {
    () => {
        "
    INSERT INTO rewritten_skills VALUES
    ('Tone change',
     'Take the tone wanted and who will read it from the request. When it doesn''t say, pick the '
     || 'likeliest from the text and its reader, and name it in the line on what changed. Keep '
     || 'every fact, request and date as it was, and change only word choice, sentence length '
     || 'and how directly things are said. For warmer, add a plain thanks where it fits and turn '
     || 'blunt commands into requests. For firmer, cut hedges such as just, maybe and I think, '
     || 'and state the request and its deadline outright. For more formal, drop slang and use '
     || 'full sentences. Don''t add flattery or apologies the writer didn''t mean. Give the '
     || 'rewrite, then one line on what changed. It''s finished when the text reads in the new '
     || 'tone and every point from the original is still there.'),
    ('Cutting to length',
     'Cut to the length the request gives, and land within about five percent of it. When it '
     || 'gives none, cut to about half and say so. Find the main point and the points that hold '
     || 'it up, and cut around them. Cut in this order: repeated ideas, filler and slow openings, '
     || 'long examples, background the reader already knows, then the lesser points. Shorten '
     || 'wordy phrases, such as due to the fact that to because. Keep names, numbers, dates and '
     || 'requests exactly as they were, and never change the meaning to save words. Give the '
     || 'word count of the result. It''s finished when the text is at the target length and a '
     || 'reader still gets every main point.'),
    ('Draft feedback',
     'Take what the draft is for, who will read it and what kind of feedback the writer wants, '
     || 'such as big picture or line edits, from the request and the draft itself. When '
     || 'something isn''t said, name the reader and purpose you assumed at the top. Start with '
     || 'whether the draft does its job for that reader, and name what works so the writer keeps '
     || 'it. Then give the few changes that would help most, biggest first, such as a buried main '
     || 'point, a missing step or a section that could go. For each, point to the place, say '
     || 'where a reader would struggle and suggest a fix. Keep line edits apart, after the big '
     || 'points. Comment on the writing, never the writer. It''s finished when the writer knows '
     || 'the top three changes to make and where.'),
    ('Report structure',
     'Take who reads the report and what they need to decide or do with it from the request. '
     || 'When it doesn''t say, name the likeliest reader and decision at the top of the outline. '
     || 'Put the answer up front: the findings and any recommendation in a few lines. Then order '
     || 'the sections by what the reader needs next, usually the findings, the evidence for '
     || 'each, the method and its limits, then appendices. Give each section a heading that '
     || 'states its point, such as Costs rose 12 percent in the third quarter, not only Costs. '
     || 'Put each table or chart next to the text about it. Keep the method short, enough for a '
     || 'reader to trust the results. It''s finished when the outline shows every section with '
     || 'its heading, the point it makes and the evidence it uses.'),
    ('Slide outline',
     'Take how long the talk is and who it''s for from the request, and plan about one slide '
     || 'for every one or two minutes. When it doesn''t say, plan a 20-minute talk for the '
     || 'likeliest audience and say so. Give each slide a title that states its message as a '
     || 'full sentence, such as Support tickets fell by half after the new guide, then two or '
     || 'three supporting points or a suggested chart. Order the slides as a story: the problem, '
     || 'what was found, what it means and what to do. Open with the main message and close with '
     || 'the request or next step. Move detail that doesn''t fit into speaker notes or an '
     || 'appendix slide. It''s finished when reading only the slide titles, in order, tells the '
     || 'whole story.'),
    ('Resume bullets',
     'Start each line with a strong verb, such as led, built, cut or grew, in the past tense for '
     || 'past jobs and the present for the current one. Say what the person did and what came of '
     || 'it, with a number where they have one, such as Cut month-end close from 10 days to 6. '
     || 'When a number isn''t given, mark a place for it instead of making one up, such as [add '
     || 'the percent]. Keep each line under two lines of text, and drop duties anyone in the '
     || 'role would have. Put the lines that match the job they want first. It''s finished when '
     || 'each line shows an action and a result, and none claims anything the person didn''t '
     || 'say.'),
    ('Research question',
     'Start from what the person will do with the answer, since that decides which question '
     || 'matters. When the request doesn''t say, name the likeliest use as an assumption. Narrow '
     || 'the topic by who, where, when and what is measured, such as How did remote work change '
     || 'hiring time at US software firms from 2020 to 2024. Make it a question evidence can '
     || 'answer, not a matter of taste. Split a question that covers more than one thing into '
     || 'two or three smaller ones. List the terms that need a clear meaning, such as what counts '
     || 'as remote, and say what''s out of scope. It''s finished when the question names the '
     || 'subject, the measure and the limits, and you can picture the evidence that would answer '
     || 'it.'),
    ('Interview questions',
     'Take what the interviews are for and who will answer from the request, such as '
     || 'customers, job candidates or experts. When it doesn''t say, pick the likeliest and say '
     || 'so. Write open questions that draw out a story or an example, such as Tell me about the '
     || 'last time you filed your taxes, rather than Do you like your tax software. Leave out '
     || 'questions that suggest an answer or cover two things at once. Go from easy and general '
     || 'to specific and sensitive, and add a follow-up prompt under each, such as What happened '
     || 'next. Plan about one main question for every five minutes. It''s finished when every '
     || 'question is open, neutral, covers one thing, and ties to something the person wants to '
     || 'learn.'),
    ('Survey design',
     'Start from the decisions the survey will inform, and cut any question that doesn''t feed '
     || 'one. Keep each question to one thing, in neutral words, never a leading one such as How '
     || 'much do you love our app. Give answer choices that don''t overlap and cover every case, '
     || 'such as 0 to 4, 5 to 9 and 10 or more, adding other or not sure where needed. Use one '
     || 'rating scale throughout, labeled at both ends. Put easy questions first, and personal '
     || 'ones, such as age or income, last and optional. Keep it to about five minutes. It''s '
     || 'finished when each question maps to a decision and every answer can be counted '
     || 'cleanly.'),
    ('Study guide',
     'Take what the exam or goal covers and how it''s tested, such as multiple choice or '
     || 'essays, from the request or the syllabus. When neither says, cover every topic in the '
     || 'material and say so. Organize the guide by topic, in the order the course taught them. '
     || 'For each topic, give the key ideas in a few lines, the terms to know with short '
     || 'definitions, and one worked example or problem. Mark what the material stresses most, '
     || 'such as what the syllabus lists as an outcome. Add a few questions per topic to answer '
     || 'from memory. Keep it much shorter than the source, since its job is review. It''s '
     || 'finished when every topic in scope has its key ideas, terms and a practice question.'),
    ('Flashcards',
     'Put one fact, term or idea on each card: a short question on the front and the answer on '
     || 'the back. Word the front so the student has to recall the answer, such as What does '
     || 'mitosis produce, rather than pick from choices. Keep answers to a word, a number or a '
     || 'sentence, and split a long answer into several cards. For vocabulary, make cards both '
     || 'ways, term to meaning and meaning to term. Use the course''s own terms. Give the cards '
     || 'as a two-column table, Front and Back, so they can be pasted into a flashcard app. It''s '
     || 'finished when every key term and fact in the material has a card and each card has one '
     || 'clear answer.'),
    ('Practice quiz',
     'Match the number of questions, the topics and the format to the test the request '
     || 'describes. When it doesn''t say, write ten questions across the material, mixing '
     || 'multiple choice and short answer, and say so. Mix easy, medium and hard questions, and '
     || 'test understanding, such as using an idea on a new case, not only recall. For multiple '
     || 'choice, write wrong answers a student with a common mistake would pick, and keep the '
     || 'choices about the same length. Skip trick wording and none of the above. Number the '
     || 'questions, then give an answer key that says why each right answer is right and why '
     || 'the likeliest wrong one is wrong. It''s finished when each question has one clearly '
     || 'correct answer and the key teaches the idea behind it.'),
    ('Concept explainer',
     'Judge what the learner knows from the question, and start there. When it gives no clue, '
     || 'start from what a curious beginner knows. Give the idea in one plain sentence first, '
     || 'then build it up in small steps. Use an example or comparison from everyday life, such '
     || 'as water pressure for voltage, and say where the comparison stops working. Define each '
     || 'new term the first time it comes up. Show one worked example when the idea involves '
     || 'numbers or steps. Name the usual misunderstanding and why it''s wrong. End with a short '
     || 'question the learner can answer to test themselves. It''s finished when the learner '
     || 'could explain the idea in their own words and use it on a new example.'),
    ('Essay outline',
     'Take the essay question, the length and the style the class expects from the request or '
     || 'the assignment. When the length isn''t given, plan for about 1,500 words and say so. '
     || 'Write a thesis in one or two sentences that takes a position someone could argue with. '
     || 'Plan three to five body points that each back the thesis, each with a topic sentence, '
     || 'the evidence or examples for it, and a line on how it supports the thesis. Add the '
     || 'strongest counterargument and a reply to it. Note where each piece of evidence comes '
     || 'from so it can be cited. Plan an introduction that leads to the thesis and a conclusion '
     || 'that says why it matters. It''s finished when every body point supports the thesis and '
     || 'has its evidence named under it.'),
    ('Pivot table',
     'Take the question the summary should answer, such as sales by region and month, and the '
     || 'app it''s for from the request. When the question isn''t given, sum up the main number '
     || 'by the likeliest grouping and name it, and when the app isn''t, give the steps for '
     || 'Excel. Check the data first: one header row, no blank rows or merged cells, and one '
     || 'kind of value per column. Put the main grouping in rows, a second one in columns only '
     || 'if it helps, and the number to sum up in values, with the right function, such as sum '
     || 'for amounts, count for orders and average for prices. Add a filter for anything the '
     || 'person wants to switch between. Give the steps for their app, and say how to refresh it '
     || 'when the data changes. It''s finished when the table answers the question and its totals '
     || 'match the source data.'),
    ('Formula fixing',
     'Work from the formula, what it should return, what it returns instead, and a sample of '
     || 'the cells it uses, as the request or the file gives them. When the expected result '
     || 'isn''t given, work it out from the labels around the cell and say what you took it to '
     || 'be. Read the error first: #REF! means a cell it used was deleted, #N/A a lookup found no '
     || 'match, #VALUE! text where a number belongs, and #DIV/0! a zero or blank divisor. For a '
     || 'wrong answer, look for references that shifted when the formula was copied, numbers '
     || 'stored as text, extra spaces, ranges that miss new rows, and lookups set to approximate '
     || 'match. Explain the cause in plain words, then give the fixed formula and what changed. '
     || 'It''s finished when the fixed formula gives the expected result on the sample and keeps '
     || 'working when copied down.'),
    ('Data dictionary',
     'List every table and column. For each column, give its name, what it holds in plain '
     || 'words, its type, its unit or format, such as US dollars or YYYY-MM-DD, whether it can be '
     || 'empty, and its allowed values or range, with an example value. Mark the columns that '
     || 'identify a row, and say which columns link to other tables. Note where the data comes '
     || 'from and how often it updates. Flag each column whose meaning you''re guessing, so the '
     || 'person can check it. It''s finished when someone new could write a correct query or '
     || 'formula from the dictionary alone.'),
    ('Shell commands',
     'Write for the shell and system the request or the workspace shows, such as Bash on '
     || 'Linux, zsh on macOS or PowerShell on Windows, since commands differ. When neither '
     || 'shows, write for Bash and say so. Give each command in a code block the person can '
     || 'copy, then explain it part by part, flag by flag, in plain words. Prefer tools that come '
     || 'with the system, and say when one needs installing. Quote paths and variables so '
     || 'spaces in names don''t break the command. Say which commands change, move or remove '
     || 'files, so the person knows before running them. It''s finished when the commands do '
     || 'the task on the person''s system and they can tell what each part does.'),
    ('Regular expressions',
     'Write the pattern for the language or tool the request names, such as Python, '
     || 'JavaScript, grep or a spreadsheet, since the syntax differs. When none is named, write '
     || 'it for Python and say so. Use the examples the request gives of text that should '
     || 'match and text that shouldn''t, and write your own when it gives none. Write the '
     || 'simplest pattern that matches every good example and none of the bad ones. Anchor it '
     || 'with ^ and $ when the whole value has to match. Use a lazy match or a negated class '
     || 'where .* would run too far. Explain each piece in a short list, then list the examples '
     || 'with whether each matches. It''s finished when the pattern matches every good example, '
     || 'rejects every bad one, and the person can read how.'),
    ('Script writing',
     'Take what the task is, what goes in, what should come out, and which language the '
     || 'person can run, such as Python, Bash or PowerShell, from the request and the '
     || 'workspace. When the language isn''t clear, use Python, and state any input or output '
     || 'you assumed. Use the standard library where it does the job, and list any package to '
     || 'install. Put settings the person may change, such as folder paths, at the top. Handle '
     || 'the likely problems, such as a missing file or empty input, with a clear message '
     || 'instead of a crash. Print what the script did, such as how many files it renamed. '
     || 'Comment only the parts that aren''t obvious. Give the command to run it and an example '
     || 'of its output. It''s finished when the script runs as given and does the whole task on '
     || 'the person''s example.'),
    ('Priority sort',
     'Take what the person is trying to achieve this period from the request, since priority '
     || 'depends on the goal. When it doesn''t say, name the likeliest goal at the top and sort '
     || 'by it. Rate each item high, medium or low for value toward that goal and for effort, '
     || 'and note any deadline or item others wait on. Put first what''s urgent or holding '
     || 'others up, then high value for low effort, then high value for high effort, and last '
     || 'the low-value items, which are candidates to drop. Give one line of reason for each '
     || 'place. Say what you''d stop or put off to make room, and flag items you can''t rate '
     || 'without more to go on. It''s finished when the list is in order, every item has a '
     || 'reason, and the person can see what to do first and what to drop.'),
    ('Checklist making',
     'Take what the checklist is for and when it''s used from the request, such as before a '
     || 'release or on a new hire''s first day, and name it in the title. List the steps in the '
     || 'order they happen, each a short action that can be ticked, such as Back up the '
     || 'database. Keep the steps people tend to forget or that cause harm when missed, and drop '
     || 'the obvious ones. Group the items under a few headings when there are more than about '
     || 'ten, and name who does each when more than one person is involved. Add how to tell an '
     || 'item is done when it isn''t obvious. It''s finished when someone new could run the '
     || 'process from the checklist alone.'),
    ('Budget plan',
     'Take the period, the money available and the costs already known from the request. When '
     || 'one is missing, use a reasonable figure and mark it as an assumption. List spending by '
     || 'category, such as people, tools, travel and marketing, each with an amount and the '
     || 'assumption behind it, such as 3 contractors at 40 hours a month. Keep one-time costs '
     || 'apart from recurring ones, and fixed costs apart from ones that grow with use. Add a '
     || 'contingency line, often 5 to 10 percent, and say why. Add up the totals with the '
     || 'calculator and compare them with the money available. Give it as a table that pastes '
     || 'into a spreadsheet, with guesses marked. It''s finished when every line has an amount '
     || 'and an assumption, and the total is set against what''s available.'),
    ('SWOT analysis',
     'Take what the analysis is for, such as a product, a team or a new market, and who it''s '
     || 'measured against from the request. When it doesn''t say, pick the likeliest and say so '
     || 'at the top. List strengths and weaknesses the organization controls, and opportunities '
     || 'and threats from outside it, such as market shifts or new rules. Make each point '
     || 'specific, with a fact where you can, such as We deliver two days faster than our main '
     || 'rival, not Good service. Keep three to six points in each box, the ones that matter '
     || 'most. Then draw out what to do: use strengths to take opportunities, and shore up '
     || 'weaknesses a threat could hit. It''s finished when each box holds specific points and '
     || 'the analysis ends with a few actions.'),
    ('Competitor scan',
     'Use the competitors and points the request names, such as price, features, service and '
     || 'reviews, or pick them and say so. Gather facts from each company''s own site, pricing '
     || 'page, reviews and recent news, and note each date, since prices and features change. '
     || 'Put the comparison in a table, one row per competitor and one column per point, with a '
     || 'source for each fact. Mark what you couldn''t find instead of guessing. Then sum up '
     || 'where each one is strong, where the person''s offer stands out or falls behind, and any '
     || 'gap in the market. It''s finished when every cell holds a sourced fact or says unknown, '
     || 'and the summary names the main takeaways.');
"
    };
}
pub(super) use rewrites;
