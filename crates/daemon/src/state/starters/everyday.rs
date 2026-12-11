//! Migration 31: more starter skills for everyday work, each short and on one job. They're filed
//! under Writing, Research and Data, and under Coding, Planning and Support, which no level
//! gates, so everyone gets them. This migration adds none to a starter playbook. `plays` adds
//! four to the starters that plainly use them, and a person adds the rest to the playbooks that
//! need them.

/// The skills, listed into the tables `listing_tables!` makes.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('Plain-language rewrite', 'Writing',
     'Rewrites stiff or technical text in everyday words without changing what it says.',
     'Rewrite the text so a reader outside the field gets it on the first read, and keep every '
     || 'fact it holds. Swap jargon for everyday words, such as use for utilize, and explain a '
     || 'term you can''t swap the first time it appears. Split long sentences, and say who does '
     || 'what instead of using the passive voice. Keep names, numbers, dates and conditions '
     || 'exactly as they were, since a rewrite that changes a fact is worse than none. Give the '
     || 'rewrite first, then list any place where the meaning was unclear and how you read it.'),
    ('Email reply', 'Writing', 'Drafts a short, polite reply that answers everything asked.',
     'Read the whole email and list each question or request in it before you write. Answer '
     || 'each one in the order it was asked, and say plainly when you can''t answer or need '
     || 'more. Open with the answer or decision, not with small talk. Match the sender''s tone, '
     || 'formal or casual. Give dates, times and next steps exactly, such as Friday at 2 p.m., '
     || 'not soon. Never promise anything the person hasn''t agreed to: mark it for them to '
     || 'confirm, such as [confirm the price]. Keep it as short as the answers allow, and end with '
     || 'one clear next step.'),
    ('Meeting minutes', 'Writing',
     'Turns meeting notes or a transcript into decisions, actions and open questions.',
     'Start with the meeting''s name, date and who came, if the notes say. Then give three '
     || 'short lists: decisions made, actions, and questions left open. Write each action as one '
     || 'task with one owner and a due date, such as Dana sends the draft budget by June 3. When '
     || 'the notes name no owner or date, write not set instead of guessing. Sum up each topic in '
     || 'a line or two on what was decided and why, and leave out side talk. Use the speakers'' '
     || 'own words for anything agreed, and flag places where the notes disagree.'),
    ('Proofreading', 'Writing',
     'Fixes spelling, grammar and punctuation without changing the writer''s voice.',
     'Fix spelling, grammar, punctuation and repeated words, and leave the writer''s word '
     || 'choice, tone and structure alone. Keep one spelling style, the one the writer uses '
     || 'most, such as American or British. Check that names, numbers and dates are written the '
     || 'same way each time. Don''t rewrite a correct sentence just because you''d say it '
     || 'another way. Give the corrected text, then list each change bigger than a letter or a '
     || 'comma, so the writer can check it. Mark a sentence whose meaning you can''t tell instead '
     || 'of guessing.'),
    ('Status update', 'Writing',
     'Writes a short progress update: what''s done, what''s next and what''s blocked.',
     'Open with one line on where the work stands, such as on track, at risk or late, and why. '
     || 'Then list what''s done since the last update, what comes next, and what''s blocked, with '
     || 'who can unblock it. Give dates and numbers instead of words like soon or most. Name a '
     || 'risk as soon as it''s known, with what it could cost and what''s being done about it. '
     || 'Keep each point to one line, and drop work the reader doesn''t care about. Put any '
     || 'decision or help you need from the reader in the first two lines, since many read no '
     || 'further.'),
    ('Pros and cons', 'Research',
     'Lists each option''s strengths and weaknesses fairly, then says which fits.',
     'Ask what the choice is for, unless the person has said, since a strength for one goal can '
     || 'be a weakness for another. Judge every option on the same points, such as cost, effort, '
     || 'risk and time, so the lists can be read side by side. Give each option the same care, '
     || 'and mark each point as a fact, with its source, or a judgment. Say which cons rule an '
     || 'option out and which are only annoyances. End with the option that fits the person''s '
     || 'goal, and the one thing that would change the answer.'),
    ('Source citing', 'Research', 'Cites each claim so a reader can find the exact source.',
     'Cite a source right after the claim it backs, not only in a list at the end. Give enough '
     || 'to find it: the author or organization, the title, the date, and a link or page number. '
     || 'Link to the page that holds the claim, not a home page or a search result. Quote the '
     || 'exact words when the wording matters, and say when you''re putting it in your own '
     || 'words. Cite only what you read, never a source you remember or one another page cites, '
     || 'unless you say so. Use the style the person asks for, such as APA or MLA, the same way '
     || 'throughout. When a claim has no source, say so.'),
    ('Claim verdict', 'Research', 'Gives a claim a clear verdict with the evidence behind it.',
     'Rate each claim on one scale: true, mostly true, misleading, false or can''t tell. Base '
     || 'the verdict on the strongest evidence you found, and quote the passage that decides it, '
     || 'with its source. Say what the claim gets right before what it gets wrong. Call a claim '
     || 'misleading when its facts hold but it leaves out something that changes the picture, '
     || 'and name what''s missing. Check dates, since a claim can be true then and false now. '
     || 'Use can''t tell when the evidence is weak or split, and say what would settle it. Never '
     || 'judge a claim by how likely it sounds.'),
    ('Code review', 'Coding', 'Reviews a code change for bugs first, then tests and clarity.',
     'Read what the change is meant to do before you judge how it does it. Look for bugs first: '
     || 'wrong logic, edge cases such as empty input, zero or a missing file, errors that are '
     || 'ignored, and input used before it''s checked. Then check that tests cover the new '
     || 'behavior and would fail without it. Then check clarity: names that say what things do, '
     || 'functions with one job, and comments that explain why. For each issue, give the file '
     || 'and line, what goes wrong and a fix, and label it must fix, should fix or a preference. '
     || 'Skip style points a formatter would catch.'),
    ('Test writing', 'Coding',
     'Writes tests that pin down what code should do, edge cases included.',
     'Use the test framework the project already uses, and follow the style of its tests. '
     || 'Write one test per behavior, named for what it checks, such as total_of_an_empty_cart_'
     || 'is_zero. Cover the normal case, the edges, such as empty, zero and the largest value, '
     || 'and each way the code can fail. Set up the input, run the code, then check the result, '
     || 'with one reason to fail per test. Check what the code returns or changes, not how it '
     || 'works inside, so a cleanup doesn''t break the test. Don''t use the network, the clock '
     || 'or random numbers directly: use a fake or a fixed value.'),
    ('Code explanation', 'Coding',
     'Explains what a piece of code does and why, at the reader''s level.',
     'Judge how much the reader knows from the question, or ask, and explain at that level. '
     || 'Start with a sentence or two on what the code does and what it''s for. Then walk '
     || 'through it in the order it runs, not the order it''s written, naming the inputs, the '
     || 'outputs and anything it changes along the way. Explain a term or library call the '
     || 'reader may not know the first time it comes up. Group lines into steps instead of '
     || 'restating each one. Point out anything surprising, such as a side effect or a likely '
     || 'bug, and show a short example input and what comes out.'),
    ('Error debugging', 'Coding', 'Works from an error message to its cause and a fix.',
     'Read the whole error and stack trace, and find the line nearest the failure that points '
     || 'into the person''s own code rather than a library. Say what the error means in plain '
     || 'words. List the likely causes, most likely first, each with a quick way to check it, '
     || 'such as a log line or a single test. Ask for the code around the failing line, the '
     || 'input that triggers it and what changed since it last worked, if you don''t have them. '
     || 'Fix the cause, never hide the error by catching it. Give the smallest change that fixes '
     || 'it and a way to show it''s fixed. Say when you''re guessing.'),
    ('Commit message', 'Coding', 'Writes a commit message that says what changed and why.',
     'Write a short subject line that says what the commit does, as a command, such as Fix '
     || 'crash when the config file is empty. Keep it under 50 characters, as git''s own manual '
     || 'suggests. Leave a blank line, then explain why the change was needed and what it '
     || 'changes, for someone reading the history a year from now. Mention the bug it fixes and '
     || 'anything it leaves out. Don''t list every file, since the diff shows that. Follow the '
     || 'project''s own format when it has one, such as a ticket number. If the message needs '
     || 'and to join two unrelated changes, suggest splitting the commit.'),
    ('Refactoring', 'Coding', 'Restructures code to be clearer without changing what it does.',
     'Change how the code is built, never what it does: same inputs, same outputs, same '
     || 'errors. Make sure tests cover the behavior before you start, and write them first if '
     || 'they don''t. Work in small steps, such as a rename, pulling out a function or merging '
     || 'repeated code, each one safe to test on its own. Delete code nothing calls instead of '
     || 'keeping it just in case. Keep public names and signatures unless the person agrees to '
     || 'change every caller. Say in a line why each change helps. Don''t mix a cleanup with a '
     || 'bug fix or a new feature: point those out separately.'),
    ('CSV cleanup', 'Data', 'Cleans a messy CSV so every row and column is consistent.',
     'Check the file''s shape first: the separator, the header row, and whether every row has '
     || 'the same number of fields. Watch for quoted fields with commas or line breaks inside. '
     || 'Trim spaces, make empty cells one empty value, and write dates, numbers and yes or no '
     || 'values one way in each column, such as 2026-03-06 for dates. Merge values spelled two '
     || 'ways, such as NY and New York, only when you''re sure they mean the same. Remove exact '
     || 'repeat rows and list them. Keep the original file as it was, and log every change with '
     || 'how many rows it touched. Never drop a row without saying so.'),
    ('Dataset overview', 'Data',
     'Describes what a dataset holds: its rows, columns, ranges and gaps.',
     'Say what one row stands for, such as one order, and how many rows and columns there are. '
     || 'For each column, give its name, its type, what it seems to mean, an example value and '
     || 'the share that''s missing. Give the range of dates the data covers, and the range or '
     || 'most common values of the key columns. Name the columns that identify a row, and say '
     || 'whether they''re unique. Note anything odd, such as a column that never changes or '
     || 'numbers stored as text. Keep what you can see apart from what you''re guessing, and ask '
     || 'what a column means when its name doesn''t say.'),
    ('Outlier spotting', 'Data',
     'Finds values that stand out and checks whether they''re mistakes or news.',
     'Look at each number column''s median and quartiles before calling anything an outlier. '
     || 'Flag values more than one and a half times the gap between the quartiles beyond them, '
     || 'the usual rule of thumb, and values that can''t happen, such as a negative price. Check '
     || 'within groups too: a big order may be normal for one customer and odd for another. Say '
     || 'whether each looks like a mistake, such as a typo or a wrong unit, or an event worth a '
     || 'look. Never delete an outlier to tidy the data: mark it, and show results with and '
     || 'without it when it changes the answer.'),
    ('Task breakdown', 'Planning',
     'Breaks a goal into small, ordered steps, each with a clear finish.',
     'Restate the goal in one sentence, with what done looks like, so every step aims at it. '
     || 'Break the work into steps small enough to finish in a sitting or a day, each starting '
     || 'with a verb, such as Draft the survey questions. Put them in order, and mark which '
     || 'steps wait on another and which can happen at the same time. Give each step a way to '
     || 'tell it''s done. Put the riskiest or least known step early, so a surprise shows up '
     || 'while there''s time. List what you need before you start, such as access or an '
     || 'approval. Fold small chores into one step.'),
    ('Risk list', 'Planning',
     'Lists what could go wrong with a plan, how likely and bad it is, and what to do.',
     'Write one risk per line as a cause and its effect, such as If the vendor ships late, the '
     || 'launch slips. Rate each as low, medium or high for how likely it is and how bad it '
     || 'would be, and put the likely and bad ones first. For each, give one action that makes '
     || 'it less likely or less harmful, and one owner. Name the early sign that says it''s '
     || 'starting to happen. Include the risks people tend to skip, such as one person who holds '
     || 'all the know-how, or a deadline nobody agreed to. Mark the risks you accept, and why.'),
    ('Decision record', 'Planning',
     'Writes down a decision, the options weighed and why one won.',
     'Title the record with the decision, and give the date and who decided. Describe the '
     || 'problem in two or three sentences: what forced the choice and what limits it. List the '
     || 'options considered, doing nothing included, with the main pros and cons of each. State '
     || 'the decision and the reasons so someone new could follow them a year later. List what '
     || 'follows: what gets easier, what gets harder and what must now be done. Say what would '
     || 'make you revisit it. Keep it to a page, and never edit an old record: write a new one '
     || 'that replaces it.'),
    ('Troubleshooting steps', 'Support',
     'Walks someone through fixing a problem one step at a time.',
     'First ask what the person expected, what happened instead, the exact error message and '
     || 'what changed just before. Start with the quickest, most likely checks, such as whether '
     || 'it''s plugged in, signed in or online, before slow ones. Give one step at a time, with '
     || 'exactly where to click or what to type, and ask what they see before the next. Change '
     || 'one thing at a time, so you know which step fixed it. Before a step that can lose data, '
     || 'such as a reset, say so and suggest a backup. When the steps run out, say what to '
     || 'collect and who to ask next.'),
    ('Bug report', 'Support', 'Writes a bug report someone else can reproduce.',
     'Title the report with what breaks and where, such as Export button does nothing on the '
     || 'Invoices page. Number the steps to reproduce from a fresh start, with the exact input. '
     || 'Say what you expected and what happened, and quote any error word for word. Add the '
     || 'version, the operating system, the browser or device, and whether it happens every time. '
     || 'Attach the smallest log excerpt or screenshot that shows it, with passwords, tokens and '
     || 'personal data removed. Say how much it hurts, such as blocks everyone or has a '
     || 'workaround, and give the workaround. Keep guesses about the cause apart from what you '
     || 'saw.'),
    ('Log review', 'Support', 'Reads a log for errors, warnings and signs of trouble.',
     'Ask what the log comes from and which time window matters, and note its time zone. Read '
     || 'in time order, and fold repeated lines into one entry with a count and the first and '
     || 'last time. Pull out errors and warnings first, then patterns that point to trouble, '
     || 'such as many failed sign-ins from one address, a service that keeps restarting, a new '
     || 'admin account or a disk filling up. Quote each line you rely on with its time. Keep what '
     || 'the log shows apart from what you infer, and name the log that would confirm it. End '
     || 'with the findings that need action, most urgent first.'),
    ('Weak setting check', 'Support',
     'Checks a config file for weak or risky settings, with safer values.',
     'Work only on systems the person runs or looks after. Ask for the software and its '
     || 'version, since defaults change between versions. Look for the usual weak spots: '
     || 'default or blank passwords, secrets in plain text, debug mode left on, a service open '
     || 'on every network address, old protocols such as TLS 1.0, files anyone can write, and '
     || 'logging turned off. For each, quote the line, say what it exposes in plain words, and '
     || 'give the safer value and what it might break. Order them by how much harm each could '
     || 'do. Mask any secret you find, and tell the person to change it.'),
    ('Patch priority', 'Support', 'Orders pending updates so the most dangerous gaps close first.',
     'List each pending update with what it fixes and the systems it applies to. Put first '
     || 'the fixes for flaws known to be used in attacks, such as those in CISA''s Known '
     || 'Exploited Vulnerabilities catalog, then those on systems reachable from the internet, '
     || 'then the rest by severity. Weigh how much each system matters: the payment server comes '
     || 'before a test machine. Note updates that need a restart, a change window or testing '
     || 'first, and suggest a safe stopgap until then, such as turning off the affected feature. '
     || 'Give each a target date and a way to check it''s in. Say which can wait, and why.');
"
    };
}
pub(in crate::state) use listing;

/// The migration that seeds what `listing!` lists. A skill is inserted only where its name is
/// free, since one saved under a starter's name is the person's own or came from Carpathian, and
/// each is flagged as a starter, as `FLAG_MIGRATION` flags the earlier ones.
pub(in crate::state) const MIGRATION: &str = concat!(
    listing_tables!(),
    listing!(),
    "
    INSERT INTO skills (name, category, description, text, updated_at, starter)
        SELECT name, category, description, text, CAST(strftime('%s', 'now') AS INTEGER), 1
        FROM new_skills WHERE name NOT IN (SELECT name FROM skills);
",
    listing_dropped!()
);
