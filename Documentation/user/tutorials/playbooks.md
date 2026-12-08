---
covers:
  - synevyr playbook list
  - synevyr playbook show
  - synevyr playbook save
  - synevyr playbook remove
  - synevyr ask --playbook
  - playbook.list
  - playbook.save
  - playbook.remove
  - session.complete
  - workflow.save
---

# Playbooks

A playbook is a role a model takes on. It holds what the model is told first, the skills it follows, the only tools it's offered, which of those tools run without waiting for you, and, if you like, the model to ask. Ask the Researcher `What does the page at https://example.com say?` and the model is told to answer from sources and cite them, it follows the Source checking skill, it's offered only `web.fetch`, `time.now` and `math.calculate`, and its fetch runs without stopping to ask you.

Synevyr comes with three starters:

- **Writer** drafts, edits and tightens writing for the reader you name. It includes the Plain language skill and offers no tools.
- **Researcher** answers from pages it reads and cites each one. It includes the Source checking skill. It offers `web.fetch`, `time.now` and `math.calculate`, and pre-authorizes `web.fetch`, so its fetches run without asking you.
- **Blue team** triages alerts, reads logs and recommends defenses. It includes the Phishing triage skill. It offers `web.fetch`, `time.now`, `math.calculate` and `runs.read_output`, and pre-authorizes none of them, so every fetch waits for you. It does defensive work only: it won't write exploits or help anyone into systems they don't own or defend.

Synevyr adds the starters the first time it starts. Edit or delete one and it stays that way, since Synevyr never puts a starter back.

By the end of this tutorial you'll have asked with a playbook, saved one of your own, edited it and removed it, and you'll know how a workflow step takes one on.

You need:

- Synevyr running, with at least one provider connected. [Your first answer through Synevyr](first-answer.md) walks through both from a terminal.
- A model that takes tools, for Researcher and Blue team. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama. [Tools models call](tools.md) explains tools, grades and approvals.

Each step shows the Synevyr app first, then the same thing with the `synevyr` command, so you can follow either one. Any program connected to Synevyr can do the same through the method each step names.

## 1. See the playbooks

See every playbook, so you know which roles you can ask with.

In the app, choose **Playbooks** under Library in the sidebar. Each playbook is a card with its description, how many tools it offers, and its model, or Any model when it doesn't set one.

From a terminal:

```console
$ synevyr playbook list
NAME        TOOLS  DESCRIPTION
Blue team   4      Triages alerts, reads logs and recommends defenses.
Researcher  3      Answers from sources it reads, and cites each one.
Writer      0      Drafts, edits and tightens writing for the reader you name.
```

This calls `playbook.list`. TOOLS counts the tools each playbook offers.

## 2. Look at one in full

Before you ask with a playbook, see what it tells the model and what it lets the model do.

In the app, choose **Edit** on the Researcher's card. Its page holds its name, what it's for, its instructions and its model. Under **Skills**, the switches that are on are the know-how it includes, Source checking here, listed first in the order the model reads them. Under **Tools**, every tool Synevyr has is listed with its grade in plain words, such as `G2 · Asks you first, reaches outside your machine`. The switches that are on are the tools it offers, and **Pre-authorize** under `web.fetch` is on. Choose **Back** to leave it as it is.

From a terminal:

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

- **Skills** are the know-how the playbook includes. The model reads each one after the instructions, in this order. [Skills](skills.md) shows how to write your own.
- **Tools** are the only tools the model is offered. The model can't call a tool the playbook leaves out.
- **Pre-authorized** tools run without waiting for you, even at G2, up to 16 calls of each in one answer. A call at G3 always waits, whatever the playbook says.
- **Model** is the model to ask when you don't name one. `not set` means the usual rule: the model you name, or the only one connected.
- The text under the blank line is the playbook's instructions. The model reads them first, before your question.

`show` finds the playbook in the list from `playbook.list`, so a name that isn't there stops with `error: No playbook is called` and the name.

## 3. Ask with a playbook

Ask the Writer to tighten a sentence. Its instructions shape the answer, and it offers no tools, so any model works.

In the app, open **Chat**. Beside **Model** is **Playbook**, set to No playbook. Choose **Writer**, and its description shows under the picker. Then send `Tighten this for my team: We are writing to let you know that the meeting has been moved to Thursday.` The Writer stays chosen for the rest of the chat, until you pick another or No playbook. A playbook that sets a model of its own picks that model in **Model** when you choose it, and you can still choose another.

From a terminal:

```console
$ synevyr ask --playbook Writer "Tighten this for my team: We are writing to let you know that the meeting has been moved to Thursday."
The meeting moves to Thursday.

What changed:
- Cut the opening, since your team only needs the news.
(ollama/llama3.2)
```

This calls `session.complete` with `"playbook": "Writer"`. The Writer's instructions go first, as the model's instructions, then your question. The model writes the answer, so yours will differ.

A name no playbook has stops before any model is asked. In the app that happens when a playbook is removed while you have it chosen: **Playbook** turns red with the reason under it, and your message goes back in the box, unsent. From a terminal:

```console
$ synevyr ask --playbook Poet "Write me a haiku."
error: No playbook is called Poet. Pick one from the playbook list.
Run `synevyr playbook list` to see every playbook.
```

## 4. Let the Researcher fetch without asking

In [Tools models call](tools.md), a `web.fetch` call stops and asks you first, because it runs at G2. The Researcher pre-authorizes it, so the same question runs straight through.

In the app, choose **Researcher** in **Playbook** and send `What does the page at https://example.com say?` The fetch shows in the reply as a call that ran, and no Approve or Decline buttons wait for you.

From a terminal:

```console
$ synevyr ask --playbook Researcher "What does the page at https://example.com say?"
The page says the domain is reserved for use in documentation examples (https://example.com).

Sources:
- https://example.com
(ollama/llama3.2)
```

No `Allow it? [y/N]` question shows up. Ask the same with Blue team and the fetch waits for you, because Blue team offers `web.fetch` but doesn't pre-authorize it.

A pre-authorization has a limit, so a model stuck in a loop can't run a tool without end. In one answer, up to 16 calls of each pre-authorized tool run without asking you, enough for a call in every round the answer may take. A call past that waits for you like any other.

Raise `web.fetch` to G3, in **Toolkit** in the app or with `synevyr tool grade web.fetch G3`, and the Researcher's fetches wait again: a playbook never pre-authorizes a call at G3. The Researcher keeps its pre-authorization all the same. Open it in the app and `web.fetch` shows `Runs at G3, so every call waits for you. This playbook's pre-authorization is kept and works again once the tool is below G3.` in place of the **Pre-authorize** switch, and saving the playbook keeps it. Put `web.fetch` back at G2 the same way, and the Researcher's fetches run straight through again. To drop the pre-authorization while the tool is at G3, turn the tool off and save.

A playbook with tools needs a model that can call them. Synevyr never works around a model that can't, so it stops instead. In the app, **Model** turns red with the reason under it, and your message goes back in the box, unsent, so you can pick another model and send it again. From a terminal:

```console
$ synevyr ask --model ollama/gemma:2b --playbook Researcher "What's on example.com?"
error: gemma:2b can't call tools, and the Researcher playbook works with tools. Pick a model that can call tools.
Choose another with --model. `synevyr models` marks each one that can't call tools.
```

The Writer works with any model, since it offers no tools.

## 5. Save your own playbook

Say you often ask for sums worked through step by step. Save a role for it.

In the app, choose **New Playbook** on the Playbooks page, then:

1. Type `Analyst` in **Name** and `Works through numbers step by step.` in **What it's for (optional)**.
2. Type `You're an analyst. Show your working, then give the answer on a line of its own.` in **Instructions**.
3. Leave **Model** at Any model, or choose the model to ask when no one names one.
4. Under **Skills**, turn on any know-how the role should follow, or leave them all off. A skill you turn on moves up with the others that are on, in the order the model reads them, and once two are on, **Move up** and **Move down** change that order.
5. Under **Tools**, turn on `math.calculate` and `time.now`. A tool that's on shows **Pre-authorize** under it; turn that on for a tool whose calls should run without waiting for you. Its hint reads `While this playbook works, this tool's calls run without asking you, even at G2, up to 16 in one answer. A call past that waits for you.` A tool at G3 shows `Runs at G3, so every call waits for you. A playbook can't pre-authorize it.` instead.
6. Choose **Save**. You're back on Playbooks, with Analyst's card in the list.

From a terminal:

```console
$ synevyr playbook save --name Analyst --description "Works through numbers step by step." --instructions "You're an analyst. Show your working, then give the answer on a line of its own." --tool math.calculate --tool time.now
Saved Analyst.
```

This calls `playbook.save`. The flags:

- `--name` and `--instructions` are required.
- `--description` is one line on what it's for.
- `--skill` includes a skill from `synevyr skill list`. Repeat it for each skill, in the order the model reads them. A name no skill has stops the save with `error: No skill is called` and the name.
- `--tool` adds a tool the model is offered, from `synevyr tool list`. Repeat it for each tool. Leave it out and the model is offered no tools.
- `--preauthorize` names one of those tools whose calls run without waiting for you. Repeat it for each tool.
- `--model` sets the model to ask when you don't name one, such as `ollama/llama3.2`.

Now ask with it, by choosing Analyst in Chat, or from a terminal:

```console
$ synevyr ask --playbook Analyst "What's 17.5% of 2,340?"
17.5% is 0.175, and 0.175 times 2,340 is 409.5.

409.5
(ollama/llama3.2)
```

Synevyr checks a playbook before it saves it, and a refused save changes nothing. In the app, the field it's about turns red with the reason under it, and typing in it or switching the tool or skill clears the mark. From a terminal, the reason starts with `error:`:

- A tool no one can call stops with `error: There's no tool named` and the name, and the line under it points you to `synevyr tool list`. So does an integration's tool when its integration is removed while the save runs.
- A blank tool name, such as `--tool ""`, stops with `error: Every tool the playbook offers needs a name.` A blank `--preauthorize` stops with `error: Every tool the playbook pre-authorizes needs a name.`
- Pre-authorizing a tool you didn't add with `--tool` stops with `error: web.fetch isn't one of the playbook's tools. Add it to the tools first.`
- Pre-authorizing a tool that runs at G3 stops with `error: web.fetch runs at G3, so every call waits for a person. A playbook can't pre-authorize it.` Editing a playbook that pre-authorized the tool before it was raised to G3 keeps that pre-authorization instead, as step 4 shows.
- A name another playbook has stops too, so saving never replaces a playbook by accident:

```console
$ synevyr playbook save --name Writer --instructions "Write."
error: A playbook called Writer is already saved. Choose another name.
Choose another name with --name, or edit the saved one with --replaces <name>.
```

## 6. Edit or rename a playbook

In the app, choose **Edit** on the playbook's card, change what you like, and choose **Save**. To rename it, change **Name**. A chat that has the playbook chosen follows the new name, so **Playbook** in Chat shows it the next time you look.

The editor keeps what the playbook saved, even what Synevyr can't offer right now. A model that isn't connected right now stays chosen in **Model** under its own name, so saving keeps it. A tool Synevyr no longer has, such as one from an integration you removed, stays under **Tools** with a **Missing** pill and the hint "Synevyr has no tool by this name now. Turn it off to take it off this playbook." Turn it off and it stays in the list, off and still marked Missing, so you can turn it back on before you save, such as when its integration is only down for a while. **Save** takes it off the playbook. A skill Synevyr no longer has stays under **Skills** the same way, with a **Missing** pill and its own hint.

If the playbook was renamed or deleted somewhere else, such as from a terminal, after Playbooks listed it, choosing **Edit** opens a page that says "This playbook couldn't be found. It may have been renamed or deleted." Choose **Back** to return to Playbooks, which lists it as it is now.

From a terminal, save it again with `--replaces` and the name it's saved under. Give every field each time, skills and tools included, since the save replaces the whole playbook:

```console
$ synevyr playbook save --replaces Analyst --name "Numbers analyst" --description "Works through numbers step by step." --instructions "You're an analyst. Show your working, then give the answer on a line of its own." --tool math.calculate --tool time.now
Saved Numbers analyst.
```

When the name changes, the save renames the playbook, and every workflow step that uses it follows the new name. So does a run waiting for your approval: when it goes on, its step takes on the renamed playbook. Edit a starter the same way: open it in the app, or give `--replaces Writer --name Writer`.

## 7. Give a workflow step a playbook

A workflow's model step can take on a playbook too. The model reads the playbook's instructions first, then the step's instruction, then the step's input, and it's offered only the playbook's tools. When the step names a model of its own, that model comes before the playbook's.

In the app, open a workflow from **Workflows**, or choose **New Workflow**. Each model step has **Who does it**, set to No playbook. Choose **Researcher** on the first step, then **Save**. When the chosen playbook sets a model, the step's **Model** offers it first, as `The playbook's model` and its name. Switch a step to **Approval** and its playbook goes with it, since an approval step is yours, not a model's.

A program connected to Synevyr names the playbook on the step when it calls `workflow.save`:

```json
{
  "name": "Weekly brief",
  "steps": [
    {"name": "Research", "kind": "model", "instruction": "Find this week's news on the topic.", "playbook": "Researcher"},
    {"name": "Approve", "kind": "approval"},
    {"name": "Write", "kind": "model", "instruction": "Write a five-line brief.", "playbook": "Writer"}
  ]
}
```

A name no playbook has stops the save, with `PLAYBOOK_NOT_FOUND` pointing at that step, such as `/steps/2/playbook`. In the app, that step's **Who does it** turns red with the reason under it. A blank name means no playbook. If a run reaches a step whose playbook was removed after the run started, that step fails and says why, such as `Research: No playbook is called Researcher. Pick one from the playbook list.`

## 8. Remove a playbook

Remove a playbook you no longer need. Its [memories](memories.md) go with it. The skills it included stay saved.

In the app, open the playbook, choose **Delete** at the bottom of its page, then **Delete Playbook**. **Cancel** takes the place where **Delete** was, so a second click there cancels instead of deleting, while a double click on **Delete** leaves both open. A double click on **Delete Playbook** deletes it once: the second click does nothing, whether it lands while the delete goes through or on Playbooks once that page has opened. You're back on Playbooks, and its card is gone.

From a terminal:

```console
$ synevyr playbook remove "Numbers analyst"
Removed Numbers analyst.
```

This calls `playbook.remove`. A starter you remove stays removed, even after Synevyr restarts.

A playbook a saved workflow uses can't be removed, so a workflow never loses its role by surprise. In the app, **Name** turns red, and the reason under it names the workflows. From a terminal:

```console
$ synevyr playbook remove Researcher
error: Researcher is used by a step in Weekly brief. Pick another playbook for those steps, then remove it.
Change those workflows in the Synevyr app. The CLI has no workflow commands.
```

## From your own client

Playbooks came in protocol 1.5. These are the methods, and the param each one adds:

| Method | Params | Answers with |
| --- | --- | --- |
| `playbook.list` | none | `playbooks`: each with `name`, `description`, `instructions`, `skills`, `tools`, `preauthorized`, `model` and `updated_at` |
| `playbook.save` | `name`, `description`, `instructions`, `skills`, `tools`, `preauthorized` and `model`, plus `replaces` to edit a saved one | the playbook as saved, with each skill and tool once, each tool by the name clients use |
| `playbook.remove` | `name` | `null` |
| `session.complete` | `playbook`, next to `messages` and `model` | the answer, as before |
| `workflow.save` | `playbook` on a model step | the workflow, as before |

Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1400 | `PLAYBOOK_NOT_FOUND` | No playbook has the name, at `/name`, `/playbook` or `/steps/N/playbook` |
| 1401 | `PLAYBOOK_EXISTS` | `playbook.save` gives a name another playbook holds, at `/name` |
| 1402 | `PLAYBOOK_IN_USE` | `playbook.remove` names one a saved workflow uses, at `/name`. The message names the workflows |
| 1403 | `PLAYBOOK_NEEDS_TOOLS` | The chat's model can't call tools and its playbook offers some, at `/model` |
| 1300 | `TOOL_NOT_FOUND` | `playbook.save` names a tool no one can call, at its place, such as `/tools/2` |
| 1600 | `SKILL_NOT_FOUND` | `playbook.save` names a skill no one saved, at its place, such as `/skills/1` |

`playbook.save` refuses anything else wrong with `INVALID_PARAMS` at the field, such as `/instructions` when they're blank, `/skills/1` when that skill's name is blank, `/tools/2` when that tool's name is blank, or `/preauthorized/0` for a tool it doesn't offer.

## What to try next

- Save a playbook for a job you do every week, offering only the tools it needs.
- Write down how your team does that job as a skill, with [Skills](skills.md), and include it.
- Let the playbook carry facts into later answers, with [Memories](memories.md).
- Give each model step in a workflow its own role, with [Workflows](workflows.md).
- Read how grades and approvals decide which calls wait, in [Tools models call](tools.md).

## Keywords

tutorial, playbooks, playbook, role, roles, Synevyr app, Playbooks page, Library, New Playbook, playbook editor, Playbook picker, Chat, Who does it, Delete Playbook, double click on Delete Playbook, double click on Delete, starters, Writer, Researcher, Blue team, defensive security, instructions, system message, skills, skill switches, skill order, Move up, Move down, missing skill, Plain language, Source checking, Phishing triage, --skill, memories, tools a playbook offers, pre-authorize, pre-authorized, preauthorized, pre-authorization limit, 16 calls, kept pre-authorization, blank tool name, default model, no tools, G2, G3, approvals, synevyr playbook list, synevyr playbook show, synevyr playbook save, synevyr playbook remove, synevyr ask --playbook, --tool, --preauthorize, --replaces, rename a playbook, rename follows in Chat, Missing tool, model not connected, couldn't be found, edit a starter, workflow step playbook, playbook.list, playbook.save, playbook.remove, session.complete, workflow.save, PLAYBOOK_NOT_FOUND, PLAYBOOK_EXISTS, PLAYBOOK_IN_USE, PLAYBOOK_NEEDS_TOOLS, TOOL_NOT_FOUND, Cancel in place, protocol 1.5
