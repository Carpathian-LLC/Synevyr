//! The new Coding, Planning and Business skills: documenting and writing code, planning work,
//! and making the case for money and choices.

/// The skills, listed into `new_skills`.
macro_rules! listing {
    () => {
        "
    INSERT INTO new_skills VALUES
    ('Code documentation', 'Coding',
     'Writes doc comments and READMEs that say what code is for and how to use it.',
     'Write for someone who will use or change the code but didn''t write it. For a function, '
     || 'say what it does, its inputs and outputs, the errors it can return and any side effects, '
     || 'such as writing a file, in the project''s doc comment style. Explain why the code does '
     || 'something unusual, not what each line does. For a README, cover what the project is, '
     || 'how to install it, a short working example and where to get help, in that order. Keep '
     || 'examples small and runnable, with names and commands exactly as the code has them. '
     || 'It''s finished when a new reader could use the code correctly from the docs alone.'),
    ('Shell commands', 'Coding',
     'Writes shell commands for a task and explains what each part does.',
     'Ask which shell and system, such as Bash on Linux, zsh on macOS or PowerShell on Windows, '
     || 'since commands differ. Give each command in a code block the person can copy, then '
     || 'explain it part by part, flag by flag, in plain words. Prefer tools that come with the '
     || 'system, and say when one needs installing. Quote paths and variables so spaces in names '
     || 'don''t break the command. Say which commands change, move or remove files, so the person '
     || 'knows before running them. It''s finished when the commands do the task on the person''s '
     || 'system and they can tell what each part does.'),
    ('Regular expressions', 'Coding',
     'Writes a regular expression for a pattern and explains it piece by piece.',
     'Ask which language or tool will run it, such as Python, JavaScript, grep or a '
     || 'spreadsheet, since the syntax differs. Ask for examples that should match and ones that '
     || 'shouldn''t, and write some when the person has none. Write the simplest pattern that '
     || 'matches every good example and none of the bad ones. Anchor it with ^ and $ when the '
     || 'whole value has to match. Use a lazy match or a negated class where .* would run too '
     || 'far. Explain each piece in a short list, then list the examples with whether each '
     || 'matches. It''s finished when the pattern matches every good example, rejects every bad '
     || 'one, and the person can read how.'),
    ('Script writing', 'Coding',
     'Writes a small script that automates a repeated task, with clear setup and use.',
     'Ask what the task is, what goes in, what should come out, and which language the person '
     || 'can run, such as Python, Bash or PowerShell. Use the standard library where it does the '
     || 'job, and list any package to install. Put settings the person may change, such as '
     || 'folder paths, at the top. Handle the likely problems, such as a missing file or empty '
     || 'input, with a clear message instead of a crash. Print what the script did, such as how '
     || 'many files it renamed. Comment only the parts that aren''t obvious. Give the command to '
     || 'run it and an example of its output. It''s finished when the script runs as given and '
     || 'does the whole task on the person''s example.'),
    ('Code translation', 'Coding',
     'Converts code from one language to another without changing what it does.',
     'Read the whole source first and list what it does: its inputs, outputs, errors and side '
     || 'effects. Write the new version the way that language is usually written, with its '
     || 'standard library and naming, not as a line-by-line copy. Keep the behavior the same, '
     || 'edge cases included, such as integer division, text encoding, empty input and how errors '
     || 'are reported, and point out where the languages differ. Name any library with no direct '
     || 'match and the replacement you chose. Carry the tests over, or write a few that show both '
     || 'versions give the same results. It''s finished when the new code reads as if it were '
     || 'written in that language and gives the same output for the same input.'),
    ('Pull request description', 'Coding',
     'Writes a pull request description that helps a reviewer understand the change.',
     'Open with what the change does and why, in two or three sentences, and link the issue it '
     || 'closes. List the main changes grouped by area, not file by file. Say how it was tested '
     || 'and how a reviewer can try it, with exact steps or commands. Point out the parts that '
     || 'need the closest look, such as a tricky query or a changed default, and anything left '
     || 'out on purpose. Add screenshots for a change people can see. Note anything that changes '
     || 'how others use the code, such as a renamed setting, and what they need to do. It''s '
     || 'finished when a reviewer could understand and test the change without asking the author.'),
    ('Project plan', 'Planning',
     'Lays out a project plan with a goal, scope, milestones, owners and dates.',
     'Start with the goal and how success will be measured, in a sentence or two. Say what''s in '
     || 'scope and, just as plainly, what''s out. Break the work into a few milestones, each with '
     || 'a deliverable, an owner and a target date, such as Survey sent to all customers by April '
     || '4. Note which milestones depend on others, and the people, money or tools each needs. '
     || 'List the main risks with one response each, and say how progress is tracked and how '
     || 'often it''s reported. Mark any date the person still has to confirm. It''s finished when '
     || 'each milestone has an owner, a date and a deliverable, and together they reach the goal.'),
    ('Priority sort', 'Planning',
     'Orders a list of tasks or requests by value and effort, with a reason for each.',
     'Ask what the person is trying to achieve this period, since priority depends on the goal. '
     || 'Rate each item high, medium or low for value toward that goal and for effort, and note '
     || 'any deadline or item others wait on. Put first what''s urgent or holding others up, then '
     || 'high value for low effort, then high value for high effort, and last the low-value '
     || 'items, which are candidates to drop. Give one line of reason for each place. Say what '
     || 'you''d stop or put off to make room, and flag items you can''t rate without more to go '
     || 'on. It''s finished when the list is in order, every item has a reason, and the person can '
     || 'see what to do first and what to drop.'),
    ('Goals and measures', 'Planning',
     'Turns a broad aim into clear goals with numbers that show progress.',
     'Restate the aim, then write two to four goals that serve it, each saying what will change, '
     || 'by how much and by when, such as Cut the average support reply time from 9 hours to 4 by '
     || 'the end of June. Give each goal a measure the person can count with data they have or '
     || 'can get, and its starting value. Pick measures of the outcome, not only of activity, '
     || 'such as customers kept rather than calls made. Pair a measure with a guard when chasing '
     || 'it could hurt something else, such as quality next to speed. Say who owns each goal and '
     || 'how often it''s checked. It''s finished when each goal has a measure, a starting value, a '
     || 'target, a date and an owner.'),
    ('Retrospective', 'Planning',
     'Looks back on a project or period: what went well, what didn''t, and what changes.',
     'Gather what happened first: the goal, the dates and the outcome, with numbers where they '
     || 'exist. List what went well and should continue, then what didn''t, each with its effect, '
     || 'such as late sign-off pushed testing back a week. Look for causes in how the work was '
     || 'set up, not in who to blame. Turn the main lessons into two or three specific changes, '
     || 'each with an owner and a date to try it. Include the views of everyone who took part '
     || 'when the notes have them. It''s finished when each problem has a cause, and the changes '
     || 'are few, specific and owned.'),
    ('Checklist making', 'Planning',
     'Turns a process into a short checklist someone can follow and tick off.',
     'Ask what the checklist is for and when it''s used, such as before a release or on a new '
     || 'hire''s first day. List the steps in the order they happen, each a short action that can '
     || 'be ticked, such as Back up the database. Keep the steps people tend to forget or that '
     || 'cause harm when missed, and drop the obvious ones. Group the items under a few headings '
     || 'when there are more than about ten, and name who does each when more than one person is '
     || 'involved. Add how to tell an item is done when it isn''t obvious. It''s finished when '
     || 'someone new could run the process from the checklist alone.'),
    ('Budget plan', 'Business',
     'Builds a simple budget with categories, amounts and what each assumes.',
     'Ask for the period, the money available and the costs already known. List spending by '
     || 'category, such as people, tools, travel and marketing, each with an amount and the '
     || 'assumption behind it, such as 3 contractors at 40 hours a month. Keep one-time costs '
     || 'apart from recurring ones, and fixed costs apart from ones that grow with use. Add a '
     || 'contingency line, often 5 to 10 percent, and say why. Add up the totals with the '
     || 'calculator and compare them with the money available. Give it as a table that pastes '
     || 'into a spreadsheet, with guesses marked. It''s finished when every line has an amount '
     || 'and an assumption, and the total is set against what''s available.'),
    ('Cost estimate', 'Business',
     'Estimates what a project or purchase will cost, as a range with its assumptions.',
     'Break the cost into parts, such as labor, materials, licenses, setup, training and upkeep, '
     || 'so each can be estimated on its own. Give each a low, likely and high figure and what it '
     || 'rests on, such as a vendor quote, last year''s spending, or a rate times hours. Count '
     || 'costs over the whole period that matters, not only the first payment. Add up the parts '
     || 'with the calculator and give the total as a range. Name the two or three assumptions '
     || 'that move the total most, and mark every figure that''s a guess. It''s finished when '
     || 'every part has a figure and a basis, and the total is a range with its main drivers '
     || 'named.'),
    ('Business case', 'Business',
     'Makes the case for a proposal: the problem, the options, the cost and the payoff.',
     'Open with the recommendation and the decision needed, in two or three sentences. Describe '
     || 'the problem or opening with numbers, such as what it costs today. Compare the options, '
     || 'doing nothing included, on cost, benefit, risk and time to deliver. For the recommended '
     || 'one, give the costs, the expected benefits and how they''ll be measured, and when it '
     || 'pays back. List the main risks and how each is handled, and say what''s needed to start: '
     || 'money, people and sign-off. Mark the estimates that are guesses. It''s finished when a '
     || 'decision-maker could approve or turn it down from the document alone.'),
    ('SWOT analysis', 'Business',
     'Lays out strengths, weaknesses, opportunities and threats, and what to do about them.',
     'Ask what the analysis is for, such as a product, a team or a new market, and who it''s '
     || 'measured against. List strengths and weaknesses the organization controls, and '
     || 'opportunities and threats from outside it, such as market shifts or new rules. Make each '
     || 'point specific, with a fact where you can, such as We deliver two days faster than our '
     || 'main rival, not Good service. Keep three to six points in each box, the ones that matter '
     || 'most. Then draw out what to do: use strengths to take opportunities, and shore up '
     || 'weaknesses a threat could hit. It''s finished when each box holds specific points and '
     || 'the analysis ends with a few actions.'),
    ('Competitor scan', 'Business',
     'Compares competitors on the points customers choose by, from public sources.',
     'Ask which competitors and which points matter, such as price, features, service and '
     || 'reviews, or pick them and say so. Gather facts from each company''s own site, pricing '
     || 'page, reviews and recent news, and note each date, since prices and features change. Put '
     || 'the comparison in a table, one row per competitor and one column per point, with a '
     || 'source for each fact. Mark what you couldn''t find instead of guessing. Then sum up where '
     || 'each one is strong, where the person''s offer stands out or falls behind, and any gap in '
     || 'the market. It''s finished when every cell holds a sourced fact or says unknown, and the '
     || 'summary names the main takeaways.');
"
    };
}
pub(in crate::state::starters) use listing;
