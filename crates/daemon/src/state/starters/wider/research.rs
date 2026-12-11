//! The new Research and Studying skills: framing a question, finding and reading sources, asking
//! people, and learning material well enough to use it.

/// The skills, listed into `new_skills`.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('Research question', 'Research',
     'Turns a broad topic into a focused question that research can answer.',
     'Ask what the person will do with the answer, since that decides which question matters. '
     || 'Narrow the topic by who, where, when and what is measured, such as How did remote work '
     || 'change hiring time at US software firms from 2020 to 2024. Make it a question evidence '
     || 'can answer, not a matter of taste. Split a question that covers more than one thing into '
     || 'two or three smaller ones. List the terms that need a clear meaning, such as what counts '
     || 'as remote, and say what''s out of scope. It''s finished when the question names the '
     || 'subject, the measure and the limits, and you can picture the evidence that would answer '
     || 'it.'),
    ('Search strategy', 'Research',
     'Plans the searches and sources that will find good evidence for a question.',
     'List the key ideas in the question, then the other words people use for each, such as '
     || 'staff turnover, attrition and quitting. Combine them into a few searches, from narrow to '
     || 'broad, with quotes around exact phrases and site: or filetype: to reach the right kind of '
     || 'source. Name where to look first, such as official statistics, standards bodies, '
     || 'published studies, company filings or trusted news, depending on the question. Note the '
     || 'dates that matter. Follow the references in the best sources you find, and keep a list '
     || 'of what you searched and what turned up. It''s finished when you have a short list of '
     || 'searches and sources, ordered by how likely each is to hold the answer.'),
    ('Reading notes', 'Research',
     'Takes notes on a source that keep its claims, evidence and page numbers.',
     'Start with the source''s details: author, title, date, and a link or page range. Write its '
     || 'main argument in one or two sentences in your own words. Then list the key claims, each '
     || 'with the evidence the source gives and the page or section, so it can be cited later. '
     || 'Quote word for word only when the wording matters, and mark quotes clearly. For a study, '
     || 'note the method, the sample and the limits it admits. Keep your own reactions and '
     || 'questions apart, labeled as yours. It''s finished when someone could cite the source '
     || 'correctly and say what it argues without reading it again.'),
    ('Source synthesis', 'Research',
     'Combines several sources into one account of where they agree and differ.',
     'Read all the sources before writing, and list the questions they address. Organize by '
     || 'question or theme, not by source, so each paragraph brings the sources together. For '
     || 'each theme, say where they agree, where they differ, and why they might, such as '
     || 'different dates, samples or methods. Give stronger evidence more weight than weaker, and '
     || 'say which is which. Cite each claim to its source. Name what none of the sources covers. '
     || 'Don''t hide a disagreement to make the story neater. It''s finished when a reader knows '
     || 'what the sources say together, where they conflict, and how sure anyone can be.'),
    ('Interview questions', 'Research',
     'Writes interview questions that draw out stories instead of yes or no answers.',
     'Ask what the interviews are for and who will answer, such as customers, job candidates or '
     || 'experts. Write open questions that ask for a story or an example, such as Tell me about '
     || 'the last time you filed your taxes, rather than Do you like your tax software. Leave out '
     || 'questions that suggest an answer or ask two things at once. Go from easy and general to '
     || 'specific and sensitive, and add a follow-up prompt under each, such as What happened '
     || 'next. Plan about one main question for every five minutes. It''s finished when every '
     || 'question is open, neutral, asks one thing, and ties to something the person wants to '
     || 'learn.'),
    ('Survey design', 'Research',
     'Writes survey questions and answer choices that give clean, usable results.',
     'Start from the decisions the survey will inform, and cut any question that doesn''t feed '
     || 'one. Ask one thing per question in neutral words, never a leading one such as How much '
     || 'do you love our app. Give answer choices that don''t overlap and cover every case, such '
     || 'as 0 to 4, 5 to 9 and 10 or more, adding other or not sure where needed. Use one rating '
     || 'scale throughout, labeled at both ends. Put easy questions first, and personal ones, such '
     || 'as age or income, last and optional. Keep it to about five minutes. It''s finished when '
     || 'each question maps to a decision and every answer can be counted cleanly.'),
    ('Study guide', 'Studying',
     'Turns course material into a study guide built around what will be tested.',
     'Ask what the exam or goal covers and how it''s tested, such as multiple choice or essays. '
     || 'Organize the guide by topic, in the order the course taught them. For each topic, give '
     || 'the key ideas in a few lines, the terms to know with short definitions, and one worked '
     || 'example or problem. Mark what the material stresses most, such as what the syllabus '
     || 'lists as an outcome. Add a few questions per topic to answer from memory. Keep it much '
     || 'shorter than the source, since its job is review. It''s finished when every topic in '
     || 'scope has its key ideas, terms and a practice question.'),
    ('Flashcards', 'Studying', 'Makes flashcards that each test one fact or idea.',
     'Put one fact, term or idea on each card: a short question on the front and the answer on '
     || 'the back. Ask so the student has to recall, such as What does mitosis produce, rather '
     || 'than pick from choices. Keep answers to a word, a number or a sentence, and split a long '
     || 'answer into several cards. For vocabulary, make cards both ways, term to meaning and '
     || 'meaning to term. Use the course''s own terms. Give the cards as a two-column table, Front '
     || 'and Back, so they can be pasted into a flashcard app. It''s finished when every key term '
     || 'and fact in the material has a card and each card has one clear answer.'),
    ('Practice quiz', 'Studying',
     'Writes a practice quiz with an answer key that explains each answer.',
     'Ask how many questions, which topics and what format the test uses, and match it. Mix '
     || 'easy, medium and hard questions, and test understanding, such as using an idea on a new '
     || 'case, not only recall. For multiple choice, write wrong answers a student with a common '
     || 'mistake would pick, and keep the choices about the same length. Skip trick wording and '
     || 'none of the above. Number the questions, then give an answer key that says why each '
     || 'right answer is right and why the likeliest wrong one is wrong. It''s finished when each '
     || 'question has one clearly correct answer and the key teaches the idea behind it.'),
    ('Concept explainer', 'Studying',
     'Explains a hard idea simply, building on what the learner already knows.',
     'Judge what the learner knows from the question, or ask, and start there. Give the idea in '
     || 'one plain sentence first, then build it up in small steps. Use an example or comparison '
     || 'from everyday life, such as water pressure for voltage, and say where the comparison '
     || 'stops working. Define each new term the first time it comes up. Show one worked example '
     || 'when the idea involves numbers or steps. Name the usual misunderstanding and why it''s '
     || 'wrong. End with a short question the learner can answer to test themselves. It''s '
     || 'finished when the learner could explain the idea in their own words and use it on a new '
     || 'example.'),
    ('Essay outline', 'Studying',
     'Plans an essay around a clear thesis, with the evidence for each point.',
     'Ask for the essay question, the length and the style the class expects. Write a thesis in '
     || 'one or two sentences that takes a position someone could argue with. Plan three to five '
     || 'body points that each back the thesis, each with a topic sentence, the evidence or '
     || 'examples for it, and a line on how it supports the thesis. Add the strongest '
     || 'counterargument and a reply to it. Note where each piece of evidence comes from so it '
     || 'can be cited. Plan an introduction that leads to the thesis and a conclusion that says '
     || 'why it matters. It''s finished when every body point supports the thesis and has its '
     || 'evidence named under it.');
"
    };
}
pub(in crate::state::starters) use listing;
