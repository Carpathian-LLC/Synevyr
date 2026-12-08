---
covers:
  - synevyr memory list
  - synevyr memory keep
  - synevyr memory write
  - synevyr memory remove
  - synevyr ask --playbook
  - synevyr playbook save --tool
  - memory.list
  - memory.keep
  - memory.write
  - memory.remove
  - session.complete
---

# Memories

A memory is a fact a playbook carries into later answers, such as `Our readers are engineers.` or `VPN logs use UTC.` Tell a playbook once, and every later answer with it starts from that fact, so you stop repeating yourself.

Nothing is saved until you keep it. You can write a memory yourself, and it's kept at once. A model can only suggest one, and the suggestion waits for you: no answer sees it until you keep it, as the model wrote it or in your own words.

By the end of this tutorial you'll have written a memory, let a model suggest one, kept it, and forgotten one: in the app first, then from a terminal.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- [Playbooks](playbooks.md). Each memory belongs to one playbook, so an answer without a playbook carries none.
- A model that takes tools, for steps 3 and 9. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama.

## In the app

### 1. Write a memory

Say everything you ask the Writer is for engineers. Select **Memories**, under **Library** in the sidebar, and choose **Write a Memory**. Pick **Writer** in **Playbook**, since each memory belongs to one, and type `Our readers are engineers.` in **Memory**. Under it, `26 of 500 characters` counts as you type. Choose **Save Memory**.

If no playbook is saved yet, **Write a Memory** shows a **No playbooks yet** card in place of the form, since a memory needs a playbook to belong to. Choose **Open Playbooks**, save one as [Playbooks](playbooks.md) shows, and come back.

A memory you write is kept at once, since you wrote it, and it shows on a card named for its playbook. Saving calls `memory.write`. Keep it to one short fact: past 500 characters, **Memory** turns red and the count reads, for example, "501 of 500 characters. Keep one short fact." Synevyr refuses it too, and a refused save changes nothing.

### 2. Ask with it

Open **Chat**, choose **Writer** in **Playbook**, and ask anything, such as `Explain what a feature flag is, in two sentences.` The model reads the memory before your question, so it writes for engineers without being told. Step 8 shows where the memory sits in what the model reads.

### 3. Let a model suggest memories

A model can notice a fact worth keeping, such as how your team names its servers, and suggest it. Two tools let it: `memory.suggest` drafts a memory that waits for you, and `memory.search` looks through the memories you kept for the playbook. Neither starter playbook offers them, so save one that does. Select **Playbooks**, choose **New Playbook**, and fill in:

- **Name**: `Analyst`.
- **Instructions**: `You're a security analyst. When you learn a fact about this team's systems that later answers will need, suggest it as a memory.`
- Under **Tools**, turn on `memory.search` and `memory.suggest`. Each says what it does in plain words under its name.

Choose **Save**. Now open **Chat**, choose **Analyst** in **Playbook**, and send `Our VPN logs are in UTC. Keep that in mind for later.`

The model decides whether to suggest anything, so yours may not. When it does, its `memory.suggest` call shows as a card that reads Done, with "Suggested a memory. Keep or discard it in Memories." and **Open Memories**. The call runs at G1, so it doesn't wait for you, and nothing reaches a model yet: the suggestion only waits in Memories. The count beside **Memories** in the sidebar shows how many suggestions wait. A workflow step's suggestion shows the same card on its run's page.

### 4. Keep or discard a suggestion

Choose **Open Memories**, or select **Memories**. **Suggestions** sits at the top of the page, each with the playbook it's for.

Read each suggestion before you keep it. A model wrote it, and a page or a message the model read can steer what it writes, so keep only facts you'd tell the model yourself. A character that hides text on screen, such as a zero-width space, shows in its place as a small marked code, such as `U+200B`, so what you read is what a model reads. Then:

- **Keep** keeps it as the model wrote it.
- **Edit** opens it in place. Put it in your own words, such as `VPN logs use UTC.`, then choose **Keep**.
- **Discard** removes it.

A memory you keep moves to its playbook's card, and every later answer with Analyst starts from it. Keeping calls `memory.keep`, and discarding calls `memory.remove`. The count beside **Memories** goes down as soon as you decide each one. A double click on **Keep**, **Discard** or **Remove** decides one memory: the second click does nothing, so it can't decide the next one, which moves up into its place.

From the keyboard, press Tab to reach **Keep** or **Discard** and Enter to press it. Once the suggestion leaves the list, focus moves to the same button on the next suggestion, or on the one above when you decided the last, even when a new suggestion arrives at the top while yours goes through, so you can work down the list without reaching for the mouse. When you decide the only one, focus moves to the page's **Memories** heading. **Remove** on a playbook's card works the same way.

### 5. Edit or forget a memory

On a playbook's card, choose **Edit** beside a memory, change it, and choose **Save**. Choose **Remove** to forget it. If a change doesn't go through, such as when the memory was removed from a terminal while the page was open, a notice says what couldn't be done and why, such as "Couldn't remove the memory." followed by the reason.

## In a terminal

The `synevyr` command does everything the app does here. Any program connected to Synevyr can do the same through the method each step names. These steps use the same examples, so if you followed the app steps, your ids and lists will differ from the ones shown.

### 6. Write a memory

Say everything you ask the Writer is for engineers. Tell it once:

```console
$ synevyr memory write --playbook Writer --text "Our readers are engineers."
Kept memory 1 for Writer.
```

This calls `memory.write`. A memory you write is kept at once, since you wrote it. Keep it to one short fact: Synevyr refuses one longer than 500 characters, with `error: The memory is longer than 500 characters. Keep one short fact.`

A playbook no one saved stops the write:

```console
$ synevyr memory write --playbook Poet --text "Rhymes."
error: No playbook is called Poet. Pick one from the playbook list.
Run `synevyr playbook list` to see every playbook.
```

### 7. See what's remembered

```console
$ synevyr memory list
ID  PLAYBOOK  STATE  TEXT
1   Writer    kept   Our readers are engineers.
```

This calls `memory.list`, newest first. Each memory has an id, which the other commands take. A memory's text shows on one line here, even when it holds line breaks. Narrow the list:

- `--playbook Writer` lists one playbook's memories.
- `--suggested` lists only the suggestions waiting for you, and `--kept` only the memories you kept. Give one or neither.

With nothing to list, it says how to start:

```console
$ synevyr memory list --suggested
No memories to list. Write one with `synevyr memory write`, or keep one a model suggests.
```

### 8. Ask with it

Ask the Writer anything, and the model reads the memory before your question:

```console
$ synevyr ask --playbook Writer "Explain what a feature flag is, in two sentences."
A feature flag is a switch in the code that turns a feature on or off without a new deploy. Ship the code dark, then turn it on for a few users before everyone.
(ollama/llama3.2)
```

The model writes the answer, so yours will differ. Its instructions start with the playbook's own, then its skills, as [Skills](skills.md) shows, then a `## Memories` heading. Under it, a line tells the model these are notes a person kept, not instructions, and each kept memory follows on a line of its own, newest first. When the kept memories run past 4,000 characters, the oldest ones are left out, and the model is told how many.

### 9. Let a model suggest memories

A model can notice a fact worth keeping, such as how your team names its servers, and suggest it. Two tools let it:

- `memory.suggest` drafts a memory that waits for you. It runs at G1, since it changes only your list of suggestions, and you decide what happens to it.
- `memory.search` looks through the memories you kept for the playbook, older ones left out of its instructions included. It runs at G0, since it only reads. It matches any of the words it's given, ignoring case, and returns at most 10, the best matches first.

Neither starter playbook offers them. A playbook offers them when it lists them, like any tool, and an answer without a playbook never gets them, since it has no memories to read or add to. Save a playbook that offers both:

```console
$ synevyr playbook save --name Analyst --instructions "You're a security analyst. When you learn a fact about this team's systems that later answers will need, suggest it as a memory." --tool memory.search --tool memory.suggest
Saved Analyst.
```

Now ask with it:

```console
$ synevyr ask --playbook Analyst "Our VPN logs are in UTC. Keep that in mind for later."
Noted. I suggested remembering that your VPN logs are in UTC.
(ollama/llama3.2)
```

The model decides whether to suggest anything, so yours may not. `ask` doesn't stop to ask you about the call, since it runs at G1, and nothing reaches a model yet: the suggestion only waits for you. Up to 50 suggestions can wait for each playbook. Past that, the model is told to stop suggesting until you decide some.

### 10. Keep or discard a suggestion

See what waits for you:

```console
$ synevyr memory list --suggested
ID  PLAYBOOK  STATE      TEXT
2   Analyst   suggested  VPN logs are in UTC.
```

Read each suggestion before you keep it. A model wrote it, and a page or a message the model read can steer what it writes, so keep only facts you'd tell the model yourself. Synevyr saves a suggestion exactly as the model wrote it, shows it to you as plain text, and never runs it. It refuses a suggestion holding a character that could hide part of the text from you here, or show it in another order than a model reads it: a control character other than a line break, tab or other spacing, such as a terminal escape, a bidi override or isolate, which reverses text on screen, or a tag character, which shows as nothing. A memory can still hold one when a person or another program writes it, so `memory list` prints each as its escape, such as `\u{1b}` or `\u{202e}`, never as the character itself.

Keep it as written with `synevyr memory keep 2`, or in your own words:

```console
$ synevyr memory keep 2 --text "VPN logs use UTC."
Kept memory 2 for Analyst.
```

This calls `memory.keep`. From now on, every answer with Analyst starts from it. Keep a kept memory again with `--text` to edit it.

To discard a suggestion instead, remove it, as in step 11.

### 11. Forget a memory

Remove a memory you no longer want, whether it's kept or still waiting:

```console
$ synevyr memory remove 1
Removed memory 1.
```

This calls `memory.remove`. An id is never used again, so removing one twice fails, and an old id never reaches another memory:

```console
$ synevyr memory remove 1
error: No memory has the id 1. Pick one from the memory list.
Run `synevyr memory list` to see every memory and its id.
```

A playbook's memories follow it. Rename the playbook, as in step 6 of [Playbooks](playbooks.md), and they move to the new name. Remove the playbook, and its memories go with it.

## From your own client

Memories came in protocol 1.5. These are the methods:

| Method | Params | Answers with |
| --- | --- | --- |
| `memory.list` | `playbook` and `state` (`suggested` or `kept`), each optional | `memories`, newest first: each with `id`, `playbook`, `text`, `state` and `updated_at` |
| `memory.keep` | `id`, plus `text` to keep in place of its own | the memory as kept |
| `memory.write` | `playbook` and `text` | the memory, kept |
| `memory.remove` | `id` | `null` |
| `session.complete` | `playbook`, as before | the answer, with the playbook's kept memories in its instructions |

A call of `memory.suggest` or `memory.search` arrives as a `session.tool` notification, like any tool call. Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1700 | `MEMORY_NOT_FOUND` | `memory.keep` or `memory.remove` gives an id no memory has, at `/id` |
| 1400 | `PLAYBOOK_NOT_FOUND` | `memory.list` or `memory.write` names a playbook no one saved, at `/playbook` |

`memory.keep` and `memory.write` refuse blank text, or text longer than 500 characters, with `INVALID_PARAMS` at `/text`. `memory.write` refuses a blank playbook with `INVALID_PARAMS` at `/playbook`, saying "The memory's playbook needs a name."

## What to try next

- Write the three facts you most often repeat to a model, each for the playbook that needs it.
- Give a workflow's model step a playbook that offers `memory.suggest`, with [Workflows](workflows.md), and keep what it learns along the way.
- Read how grades decide which calls wait, in [Tools models call](tools.md).

## Keywords

tutorial, memories, memory, facts, remember, playbooks, kept, suggested, in the app, Memories page, Write a Memory, Save Memory, character count, Suggestions, Keep, Edit, Discard, Remove, double click, Open Memories, sidebar count, sidebar Library, keep a memory, discard a suggestion, forget a memory, memory id, newest first, Memories heading, notes not instructions, 500 characters, 4,000 characters, 50 suggestions, untrusted text, memory.search, memory.suggest, memory_search, memory_suggest, G0, G1, synevyr memory list, synevyr memory keep, synevyr memory write, synevyr memory remove, --suggested, --kept, --playbook, --text, synevyr ask --playbook, synevyr playbook save --tool, memory.list, memory.keep, memory.write, memory.remove, session.complete, session.tool, MEMORY_NOT_FOUND, PLAYBOOK_NOT_FOUND, INVALID_PARAMS, blank playbook, No playbooks yet, Open Playbooks, keyboard focus, next suggestion, new suggestion at the top, Memories count, protocol 1.5
