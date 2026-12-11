---
covers:
  - synevyr skill list
  - synevyr skill show
  - synevyr skill save
  - synevyr skill remove
  - synevyr playbook show
  - synevyr playbook save --skill
  - skill.list
  - skill.save
  - skill.remove
  - playbook.save
---

# Skills

A skill is know-how a playbook includes: how to do one kind of job well, such as triaging a phishing report or checking a source before citing it. A playbook says who the model is and what it may do. A skill says how to do one part of the work. Write it once, include it in every playbook that needs it, and edit it in one place when your team changes how it works.

Synevyr comes with 92 starter skills, each a short set of steps for one job that says what good work looks like and when it's finished. Research, Writing and Data are the starter playbooks' categories. Studying, Coding, Planning, Business and Support hold skills only:

| Category | Starters |
| --- | --- |
| Research | Source checking, Claim breakdown, Weighted comparison, Pros and cons, Source citing, Claim verdict, Research question, Search strategy, Reading notes, Source synthesis, Interview questions, Survey design |
| Writing | Plain language, Summary writing, How-to steps, Severity rating, Finding write-up, Executive summary, Remediation plan, Plain-language rewrite, Email reply, Meeting minutes, Proofreading, Status update, New email, Follow-up email, Polite decline, Meeting agenda, Meeting recap email, Tone change, Cutting to length, Headlines and titles, Draft feedback, Report structure, Key findings, Slide outline, Cover letter, Resume bullets, FAQ writing, Customer reply, Glossary |
| Data | Data quality checks, Summary statistics, SQL review, Formula building, CSV cleanup, Dataset overview, Outlier spotting, Chart choice, Pivot table, Formula fixing, Sheet layout, Data dictionary, Trend reading, Percent change, Survey results, A/B test reading |
| Studying | Study guide, Flashcards, Practice quiz, Concept explainer, Essay outline |
| Coding | Code review, Test writing, Code explanation, Error debugging, Commit message, Refactoring, Code documentation, Shell commands, Regular expressions, Script writing, Code translation, Pull request description |
| Planning | Task breakdown, Risk list, Decision record, Project plan, Priority sort, Goals and measures, Retrospective, Checklist making |
| Business | Budget plan, Cost estimate, Business case, SWOT analysis, Competitor scan |
| Support | Troubleshooting steps, Bug report, Log review, Weak setting check, Patch priority |

Every starter playbook includes the skills its work calls for, in the order the model reads them:

| Starter playbook | Skills it includes |
| --- | --- |
| Researcher | Source checking, Source citing, Research question, Search strategy, Reading notes, Source synthesis |
| Fact checker | Claim breakdown, Source checking, Search strategy |
| Comparison analyst | Weighted comparison, Source checking, Competitor scan |
| Writer | Plain language, Tone change, Cutting to length, Headlines and titles |
| Summarizer | Summary writing, Plain language, Key findings, Cutting to length |
| Technical writer | How-to steps, Plain language, FAQ writing, Glossary, Code documentation |
| Report writer | Finding write-up, Severity rating, Report structure, Key findings |
| Executive summary writer | Executive summary, Plain language, Cutting to length |
| Remediation planner | Remediation plan, Severity rating, Patch priority |
| Data analyst | Data quality checks, Summary statistics, Dataset overview, Outlier spotting, Chart choice, Trend reading, Percent change |
| Query writer | SQL review, Data dictionary |
| Spreadsheet helper | Formula building, Pivot table, Formula fixing, Sheet layout |

No starter playbook includes the rest, such as Study guide, Code review, Project plan, Budget plan, New email or Meeting agenda. Turn one on in any playbook, as step 3 shows. Each is short on purpose, so it won't know your team's own way of working: edit it, or save your own, when it needs to.

No starter stops to ask you something before it starts, so a Play can run with no one there to answer. A starter takes what it needs from your request and your workspace. When something is missing, such as which shell a command is for or who will read a report, it picks the likeliest choice, goes on, and names what it assumed in its answer. Shell commands writes for Bash unless your request or workspace shows another shell, and says so. It still names each command that changes, moves or removes files, so you can read that before you run it.

Log review, Weak setting check and Patch priority help you look after systems you run, so everyone gets them. Skills for Defense and Security Testing come from Carpathian once it grants you the level they need, as [Your Carpathian account](carpathian-account.md) shows. Until then they don't show up anywhere in the app.

A skill can serve more than one playbook. Plain language is in Writer, Summarizer, Technical writer and Executive summary writer. This tutorial uses two:

- **Plain language**, in Writer, writes so a busy reader gets the point on the first read.
- **Source checking**, in Researcher, weighs how far to trust a source before citing it.

Synevyr adds the starters once. Edit or delete one and it stays that way, since Synevyr never puts a starter back. A skill you saved before a starter came along keeps its name and its know-how, and the starter playbooks leave it out. When an update to Synevyr improves a starter's know-how, it changes only a starter you haven't edited. That's how the starters that once asked first, such as Shell commands and Writer, learned to go on and say what they assumed: a starter you'd edited kept your words. New starter skills join the starter playbooks that use them after the skills each already includes, so a starter playbook you edited keeps your choices and gains the new ones at the end. Turn off any you don't want.

By the end of this tutorial you'll have read a skill, saved one of your own, included it in a playbook, renamed it and removed it: in the app first, then from a terminal.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- [Playbooks](playbooks.md). A skill reaches a model only through a playbook that includes it.

## In the app

### 1. See the skills

Select **Skills**, under **Library** in the sidebar. The page groups skills under a heading for each category, such as **Data** and **Research**, in alphabetical order whatever their case, with the ones you saved with no category last under **No Category**. When no skill has a category, it lists them with no headings. When one does, a row of chips above the list reads **All**, then each category in use, then **No Category**, each with how many skills it holds, the chosen one in blue. Choose **Data** and only the Data skills show; choose **All** to see every one again. The page keeps your choice while the app is open, apart from the one on **Playbooks**. Each skill is a card with its name and what it's for. **Used in** on the card names each playbook that includes the skill, or reads Not in any playbook yet. Choose **Edit** on a card to read its know-how in full: the text the model gets. The page gets its list from `skill.list`.

### 2. Save your own skill

Say your team reads sign-in logs whenever it suspects a break-in. Choose **New Skill**, then fill in:

- **Name**: `Log reading`.
- **What it's for (optional)**: `Reads sign-in logs for signs of a break-in.`
- **Category (optional)**: `Research`, the heading the Skills page lists it under. The categories your skills already use show as buttons under the field, so choosing **Research** fills it in spelled the way the others are. Leave it blank and the skill goes under **No Category**.
- **Know-how**: `Read the newest lines first. Look for many failed sign-ins from one address, a sign-in from a country the account has never used, and a new admin account. Quote each line you rely on, with its time.` This is written to the model: the steps to follow and what to check.

Choose **Save**. You're back on Skills, with a card for Log reading under **Research**. Saving calls `skill.save`.

Synevyr checks a skill before it saves it, and a refused save changes nothing. The field it's about turns red with the reason under it, and typing in it clears the mark. Blank **Know-how** reads "Log reading needs its know-how: what a model does when it uses the skill." A **Name** another skill has reads "A skill called Plain language is already saved. Choose another name.", so saving never replaces a skill by accident.

### 3. Include it in a playbook

Select **Playbooks**, then choose **New Playbook**, or **Edit** on a playbook you saved. Under **Skills**, each skill has a switch, with what it's for under its name. Turn on **Log reading**, then **Source checking**. A skill you turn on moves up with the others that are on, in the order you turned them on, and a double click on its switch never turns on the skill that moves into its place. That's the order the model reads them in, after the playbook's instructions. Once two are on, **Move up** and **Move down** beside each one change the order, one place per click, and a double click moves a skill one place too. Choose **Save**, which calls `playbook.save` with `skills`.

Now choose the playbook in Chat, as in step 3 of [Playbooks](playbooks.md), and the model follows both skills. If Synevyr refuses a skill when you save, such as one removed while the page was open, that skill's switch turns red with the reason under it. Turn it off and save again.

### 4. Edit or rename a skill

Choose **Edit** on the skill's card, change what you like, and choose **Save**. A skill Carpathian sent you shows a **From Carpathian** pill in place of **Edit**, since Carpathian keeps it up to date, and it can't be changed or removed. To rename it, change **Name**. Every playbook that includes the skill follows the new name, and the next answer with one of them reads the skill as you saved it. Edit a starter the same way.

### 5. Remove a skill

Open the skill, choose **Delete** at the bottom of its page, then **Delete Skill**. **Cancel** takes the place where **Delete** was, so a second click there cancels instead of deleting, while a double click on **Delete** leaves both open. A double click on **Delete Skill** deletes it once: the second click does nothing, whether it lands while the delete goes through or on Skills once that page has opened. You're back on Skills, and its card is gone. This calls `skill.remove`, and a starter you remove stays removed.

A skill a playbook includes can't be removed, so a playbook never loses know-how by surprise. **Name** turns red, and the reason under it names the playbooks, such as "Log reading is included by Responder. Take it out of those playbooks, then remove it." Turn the skill off under **Skills** in each of them, then remove it.

## In a terminal

The `synevyr` command does everything the app does here. Any program connected to Synevyr can do the same through the method each step names. These steps use the same examples, so if you followed the app steps, Log reading is saved already: read along, or give your skill another name.

### 6. See the skills

See the skills, so you know what know-how you can include. `synevyr skill list` lists every skill by category, the categories in alphabetical order and the skills you saved with no category last, under `none`. Add `--category` to see one category, or `--category none` for the ones with no category. Its case doesn't matter:

```console
$ synevyr skill list --category studying
CATEGORY  NAME               DESCRIPTION
Studying  Concept explainer  Explains a hard idea simply, building on what the learner already knows.
Studying  Essay outline      Plans an essay around a clear thesis, with the evidence for each point.
Studying  Flashcards         Makes flashcards that each test one fact or idea.
Studying  Practice quiz      Writes a practice quiz with an answer key that explains each answer.
Studying  Study guide        Turns course material into a study guide built around what will be tested.
```

This calls `skill.list`, and the CLI picks out the category. Within a category, skills are listed by name. A category no skill is in says so:

```console
$ synevyr skill list --category Poetry
No skills in the category Poetry. Run `synevyr skill list` to see every skill.
```

### 7. Read one in full

Before you include a skill, read what it tells the model.

```console
$ synevyr skill show "Source checking"
Name         Source checking
Description  Weighs how far to trust a source before citing it.
Category     Research

Before you cite a source, check who wrote it, when, and why. Prefer the primary source, such as the study, the standard or the vendor's own advisory, over a story about it. Check the date, and say so when the answer may have changed since. Confirm a claim that matters in a second source that doesn't copy the first. Treat a page with no author, no date or a reason to sell you something as weak, and say so when it's all you found. When sources disagree, give each side with its source, and say which is stronger and why.
```

The text under the blank line is the skill's know-how, written to the model.

`show` finds the skill in the list from `skill.list`, so a name that isn't there stops:

```console
$ synevyr skill show Poetry
error: No skill is called Poetry. Run `synevyr skill list` to see every skill.
```

### 8. See which skills a playbook includes

```console
$ synevyr playbook show Researcher
Name            Researcher
Description     Answers from sources it reads, and cites each one.
Category        Research
Skills          Source checking, Source citing, Research question, Search strategy, Reading notes, Source synthesis
Tools           web.fetch, time.now, math.calculate
Pre-authorized  web.fetch
Model           not set
Plays           Plan the Search, Check the Plan (waits for your OK), Read the Sources, Write the Answer

You're a researcher. Answer from sources you read, not from memory: fetch the pages that hold the answer before you give it. Cite each source by its address next to the claim it supports. When sources disagree, say so and show both sides. When you couldn't confirm something, say so plainly instead of guessing, and say what would confirm it. Check the current date when the answer depends on it, and use the calculator for arithmetic. Keep the answer short, and list the sources at the end.
```

When you ask with the Researcher, the model reads the playbook's instructions first. Then, for each skill in the playbook's order, it reads a heading with the skill's name, such as `## Skill: Source checking`, and the skill's know-how under it. Your question comes after all of that.

### 9. Save your own skill

Say your team reads sign-in logs whenever it suspects a break-in. Save how you do it as a skill.

```console
$ synevyr skill save --name "Log reading" --description "Reads sign-in logs for signs of a break-in." --category Research --text "Read the newest lines first. Look for many failed sign-ins from one address, a sign-in from a country the account has never used, and a new admin account. Quote each line you rely on, with its time."
Saved Log reading.
```

This calls `skill.save`. The flags:

- `--name` and `--text` are required. The text is the know-how, written to the model: the steps to follow and what to check.
- `--description` is one line on what it's for.
- `--category` is the group it's listed under, such as `Research` or one of your own. Leave it out and it's listed under `none`.

Synevyr checks a skill before it saves it, and a refused save changes nothing. A category with a line break or tab stops with `error: The category has a line break, tab or other hidden character. Use one line of text.` Blank know-how stops with `error: Log reading needs its know-how: what a model does when it uses the skill.` A name another skill has stops too, so saving never replaces a skill by accident:

```console
$ synevyr skill save --name "Plain language" --text "Write."
error: A skill called Plain language is already saved. Choose another name.
Choose another name with --name, or edit the saved one with --replaces <name>.
```

### 10. Include it in a playbook

Save a playbook that includes your skill and a starter, in the order the model should read them:

```console
$ synevyr playbook save --name Responder --description "Investigates a suspected break-in." --instructions "You're an incident responder. Work out what happened, and say what to do next." --skill "Log reading" --skill "Source checking"
Saved Responder.
```

`--skill` names a skill from `synevyr skill list`. Repeat it for each skill. This calls `playbook.save` with `skills`. Now ask with Responder, as in step 3 of [Playbooks](playbooks.md), and the model follows both skills.

A name no skill has stops the save:

```console
$ synevyr playbook save --name Poet --instructions "Rhyme." --skill Poetry
error: No skill is called Poetry. Pick one from the skill list.
Run `synevyr skill list` to see every skill.
```

To include a skill in a playbook you saved already, save the playbook again with `--replaces`, as in step 6 of [Playbooks](playbooks.md). Give every field and every skill each time, since the save replaces the whole playbook.

### 11. Edit or rename a skill

Save it again with `--replaces` and the name it's saved under. Give every field each time, since the save replaces the whole skill:

```console
$ synevyr skill save --replaces "Log reading" --name "Sign-in log reading" --description "Reads sign-in logs for signs of a break-in." --category Research --text "Read the newest lines first. Look for many failed sign-ins from one address, a sign-in from a country the account has never used, and a new admin account. Quote each line you rely on, with its time."
Saved Sign-in log reading.
```

When the name changes, every playbook that includes the skill follows the new name, so `synevyr playbook show Responder` now lists `Sign-in log reading, Source checking`. The next answer with Responder reads the skill as you saved it. Edit a starter the same way, such as `--replaces "Plain language" --name "Plain language"`.

### 12. Remove a skill

A skill a playbook includes can't be removed, so a playbook never loses know-how by surprise:

```console
$ synevyr skill remove "Sign-in log reading"
error: Sign-in log reading is included by Responder. Take it out of those playbooks, then remove it.
Run `synevyr playbook show <name>` for each one, then save it again with `synevyr playbook save --replaces <name>`, leaving out this --skill.
```

Removing a playbook takes its skills out of it, and leaves the skills saved. Remove Responder, and nothing includes your skill any more:

```console
$ synevyr playbook remove Responder
Removed Responder.
$ synevyr skill remove "Sign-in log reading"
Removed Sign-in log reading.
```

This calls `skill.remove`. A starter you remove stays removed, even after Synevyr restarts.

## From your own client

Skills came in protocol 1.5, and `category` in 1.6. These are the methods, and the param `playbook.save` adds:

| Method | Params | Answers with |
| --- | --- | --- |
| `skill.list` | none | `skills`: each with `name`, `description`, `category`, `text` and `updated_at` |
| `skill.save` | `name`, `description`, `category` and `text`, plus `replaces` to edit a saved one | the skill as saved, with `updated_at` |
| `skill.remove` | `name` | `null` |
| `playbook.save` | `skills`: skill names, in the order the model reads them | the playbook as saved, with each skill once |

Each playbook in `playbook.list` carries its `skills` too. Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1600 | `SKILL_NOT_FOUND` | No skill has the name, at `/name` for `skill.remove`, or at its place in `/skills/N` for `playbook.save`, such as `/skills/1` |
| 1601 | `SKILL_EXISTS` | `skill.save` gives a name another skill holds, at `/name` |
| 1602 | `SKILL_IN_USE` | `skill.remove` names one a playbook includes, at `/name`. The message names the playbooks |

`category` came in protocol 1.6 and is optional on the wire, and a skill saved without one is uncategorized, so a client that edits a skill sends back the category it read.

`skill.save` refuses anything else wrong with `INVALID_PARAMS` at the field, such as `/text` when it's blank, or `/description` or `/category` when it runs over more than one line. `playbook.save` refuses a blank skill name the same way, at its place in `/skills/N`, with "Every skill the playbook includes needs a name."

## What to try next

- Write down how your team does a job it repeats, and include it in each playbook that does that job.
- Let a playbook carry facts into later answers, with [Memories](memories.md).
- Read how a playbook picks its tools, in [Playbooks](playbooks.md).

## Keywords

tutorial, skills, skill, know-how, playbooks, include a skill, in the app, Skills page, New Skill, Know-how field, skill order, Move up, Move down, Delete Skill, double click on Delete Skill, double click on Delete, double click on a skill switch, sidebar Library, starters, 92 starter skills, starter categories, category, categories, Coding, Planning, Support, Studying, Business, starter playbook skills, improved starters, starters never stop to ask, assumptions, likeliest choice, runs with no one there, Study guide, Flashcards, Practice quiz, New email, Follow-up email, Meeting agenda, Cover letter, Resume bullets, Pivot table, Formula fixing, Chart choice, Percent change, Regular expressions, Shell commands, Pull request description, Project plan, Priority sort, Budget plan, Business case, SWOT analysis, Competitor scan, Research question, Source synthesis, Plain-language rewrite, Email reply, Meeting minutes, Proofreading, Status update, Pros and cons, Source citing, Claim verdict, Code review, Test writing, Code explanation, Error debugging, Commit message, Refactoring, CSV cleanup, Dataset overview, Outlier spotting, Task breakdown, Risk list, Decision record, Troubleshooting steps, Bug report, Log review, Weak setting check, Patch priority, --category, uncategorized, skill list by category, Severity rating, Finding write-up, Plain language, Source checking, Writer, Researcher, system message, instructions, skill order, synevyr skill list, synevyr skill show, synevyr skill save, synevyr skill remove, synevyr playbook show, synevyr playbook save --skill, --skill, --replaces, rename a skill, edit a starter, skill.list, skill.save, skill.remove, playbook.save, skills param, blank skill name, INVALID_PARAMS, SKILL_NOT_FOUND, SKILL_EXISTS, SKILL_IN_USE, Cancel in place, protocol 1.5, protocol 1.6, --category none, categories in the app, Category field, No Category, categories in use, grouped by category, category filter, filter by category, All, From Carpathian, Carpathian skills, read only
