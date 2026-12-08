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

Synevyr comes with three starters, one in each starter playbook:

- **Plain language**, in Writer, writes so a busy reader gets the point on the first read.
- **Source checking**, in Researcher, weighs how far to trust a source before citing it.
- **Phishing triage**, in Blue team, works out whether an email is phishing, and what the team does next.

Synevyr adds the starters once. Edit or delete one and it stays that way, since Synevyr never puts a starter back.

By the end of this tutorial you'll have read a skill, saved one of your own, included it in a playbook, renamed it and removed it: in the app first, then from a terminal.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- [Playbooks](playbooks.md). A skill reaches a model only through a playbook that includes it.

## In the app

### 1. See the skills

Select **Skills**, under **Library** in the sidebar. Each skill is a card with its name and what it's for. **Playbooks** on the card names each playbook that includes it, or reads No playbook yet. Choose **Edit** on a card to read its know-how in full: the text the model gets. The page gets its list from `skill.list`.

### 2. Save your own skill

Say your team reads sign-in logs whenever it suspects a break-in. Choose **New Skill**, then fill in:

- **Name**: `Log reading`.
- **What it's for (optional)**: `Reads sign-in logs for signs of a break-in.`
- **Know-how**: `Read the newest lines first. Look for many failed sign-ins from one address, a sign-in from a country the account has never used, and a new admin account. Quote each line you rely on, with its time.` This is written to the model: the steps to follow and what to check.

Choose **Save**. You're back on Skills, with a card for Log reading. Saving calls `skill.save`.

Synevyr checks a skill before it saves it, and a refused save changes nothing. The field it's about turns red with the reason under it, and typing in it clears the mark. Blank **Know-how** reads "Log reading needs its know-how: what a model does when it uses the skill." A **Name** another skill has reads "A skill called Plain language is already saved. Choose another name.", so saving never replaces a skill by accident.

### 3. Include it in a playbook

Select **Playbooks**, then choose **New Playbook**, or **Edit** on a playbook you saved. Under **Skills**, each skill has a switch, with what it's for under its name. Turn on **Log reading**, then **Phishing triage**. A skill you turn on moves up with the others that are on, in the order you turned them on, and a double click on its switch never turns on the skill that moves into its place. That's the order the model reads them in, after the playbook's instructions. Once two are on, **Move up** and **Move down** beside each one change the order, one place per click, and a double click moves a skill one place too. Choose **Save**, which calls `playbook.save` with `skills`.

Now choose the playbook in Chat, as in step 3 of [Playbooks](playbooks.md), and the model follows both skills. If Synevyr refuses a skill when you save, such as one removed while the page was open, that skill's switch turns red with the reason under it. Turn it off and save again.

### 4. Edit or rename a skill

Choose **Edit** on the skill's card, change what you like, and choose **Save**. To rename it, change **Name**. Every playbook that includes the skill follows the new name, and the next answer with one of them reads the skill as you saved it. Edit a starter the same way.

### 5. Remove a skill

Open the skill, choose **Delete** at the bottom of its page, then **Delete Skill**. **Cancel** takes the place where **Delete** was, so a second click there cancels instead of deleting, while a double click on **Delete** leaves both open. A double click on **Delete Skill** deletes it once: the second click does nothing, whether it lands while the delete goes through or on Skills once that page has opened. You're back on Skills, and its card is gone. This calls `skill.remove`, and a starter you remove stays removed.

A skill a playbook includes can't be removed, so a playbook never loses know-how by surprise. **Name** turns red, and the reason under it names the playbooks, such as "Phishing triage is included by Blue team, Responder. Take it out of those playbooks, then remove it." Turn the skill off under **Skills** in each of them, then remove it.

## In a terminal

The `synevyr` command does everything the app does here. Any program connected to Synevyr can do the same through the method each step names. These steps use the same examples, so if you followed the app steps, Log reading is saved already: read along, or give your skill another name.

### 6. See the skills

See every skill, so you know what know-how you can include.

```console
$ synevyr skill list
NAME             DESCRIPTION
Phishing triage  Works out whether an email is phishing, and what the team does next.
Plain language   Writes so a busy reader gets the point on the first read.
Source checking  Weighs how far to trust a source before citing it.
```

This calls `skill.list`. Skills are listed by name.

### 7. Read one in full

Before you include a skill, read what it tells the model.

```console
$ synevyr skill show "Source checking"
Name         Source checking
Description  Weighs how far to trust a source before citing it.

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
Skills          Source checking
Tools           web.fetch, time.now, math.calculate
Pre-authorized  web.fetch
Model           not set

You're a researcher. Answer from sources you read, not from memory: fetch the pages that hold the answer before you give it. Cite each source by its address next to the claim it supports. When sources disagree, say so and show both sides. When you couldn't confirm something, say so plainly instead of guessing, and say what would confirm it. Check the current date when the answer depends on it, and use the calculator for arithmetic. Keep the answer short, and list the sources at the end.
```

When you ask with the Researcher, the model reads the playbook's instructions first. Then, for each skill in the playbook's order, it reads a heading with the skill's name, such as `## Skill: Source checking`, and the skill's know-how under it. Your question comes after all of that.

### 9. Save your own skill

Say your team reads sign-in logs whenever it suspects a break-in. Save how you do it as a skill.

```console
$ synevyr skill save --name "Log reading" --description "Reads sign-in logs for signs of a break-in." --text "Read the newest lines first. Look for many failed sign-ins from one address, a sign-in from a country the account has never used, and a new admin account. Quote each line you rely on, with its time."
Saved Log reading.
```

This calls `skill.save`. The flags:

- `--name` and `--text` are required. The text is the know-how, written to the model: the steps to follow and what to check.
- `--description` is one line on what it's for.

Synevyr checks a skill before it saves it, and a refused save changes nothing. Blank know-how stops with `error: Log reading needs its know-how: what a model does when it uses the skill.` A name another skill has stops too, so saving never replaces a skill by accident:

```console
$ synevyr skill save --name "Plain language" --text "Write."
error: A skill called Plain language is already saved. Choose another name.
Choose another name with --name, or edit the saved one with --replaces <name>.
```

### 10. Include it in a playbook

Save a playbook that includes your skill and a starter, in the order the model should read them:

```console
$ synevyr playbook save --name Responder --description "Investigates a suspected break-in." --instructions "You're an incident responder. Work out what happened, and say what to do next." --skill "Log reading" --skill "Phishing triage"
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
$ synevyr skill save --replaces "Log reading" --name "Sign-in log reading" --description "Reads sign-in logs for signs of a break-in." --text "Read the newest lines first. Look for many failed sign-ins from one address, a sign-in from a country the account has never used, and a new admin account. Quote each line you rely on, with its time."
Saved Sign-in log reading.
```

When the name changes, every playbook that includes the skill follows the new name, so `synevyr playbook show Responder` now lists `Sign-in log reading, Phishing triage`. The next answer with Responder reads the skill as you saved it. Edit a starter the same way, such as `--replaces "Plain language" --name "Plain language"`.

### 12. Remove a skill

A skill a playbook includes can't be removed, so a playbook never loses know-how by surprise:

```console
$ synevyr skill remove "Phishing triage"
error: Phishing triage is included by Blue team, Responder. Take it out of those playbooks, then remove it.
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

Skills came in protocol 1.5. These are the methods, and the param `playbook.save` adds:

| Method | Params | Answers with |
| --- | --- | --- |
| `skill.list` | none | `skills`: each with `name`, `description`, `text` and `updated_at` |
| `skill.save` | `name`, `description` and `text`, plus `replaces` to edit a saved one | the skill as saved, with `updated_at` |
| `skill.remove` | `name` | `null` |
| `playbook.save` | `skills`: skill names, in the order the model reads them | the playbook as saved, with each skill once |

Each playbook in `playbook.list` carries its `skills` too. Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1600 | `SKILL_NOT_FOUND` | No skill has the name, at `/name` for `skill.remove`, or at its place in `/skills/N` for `playbook.save`, such as `/skills/1` |
| 1601 | `SKILL_EXISTS` | `skill.save` gives a name another skill holds, at `/name` |
| 1602 | `SKILL_IN_USE` | `skill.remove` names one a playbook includes, at `/name`. The message names the playbooks |

`skill.save` refuses anything else wrong with `INVALID_PARAMS` at the field, such as `/text` when it's blank, or `/description` when it runs over more than one line. `playbook.save` refuses a blank skill name the same way, at its place in `/skills/N`, with "Every skill the playbook includes needs a name."

## What to try next

- Write down how your team does a job it repeats, and include it in each playbook that does that job.
- Let a playbook carry facts into later answers, with [Memories](memories.md).
- Read how a playbook picks its tools, in [Playbooks](playbooks.md).

## Keywords

tutorial, skills, skill, know-how, playbooks, include a skill, in the app, Skills page, New Skill, Know-how field, skill order, Move up, Move down, Delete Skill, double click on Delete Skill, double click on Delete, double click on a skill switch, sidebar Library, starters, Plain language, Source checking, Phishing triage, Writer, Researcher, Blue team, system message, instructions, skill order, synevyr skill list, synevyr skill show, synevyr skill save, synevyr skill remove, synevyr playbook show, synevyr playbook save --skill, --skill, --replaces, rename a skill, edit a starter, skill.list, skill.save, skill.remove, playbook.save, skills param, blank skill name, INVALID_PARAMS, SKILL_NOT_FOUND, SKILL_EXISTS, SKILL_IN_USE, Cancel in place, protocol 1.5
