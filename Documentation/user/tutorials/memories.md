---
covers:
  - synevyr memory list
  - synevyr memory keep
  - synevyr memory write
  - synevyr memory remove
  - synevyr memory promote
  - synevyr ask --playbook
  - synevyr playbook save --tool
  - memory.list
  - memory.keep
  - memory.write
  - memory.remove
  - memory.promote
  - session.complete
---

# Memories

A memory is a fact models read before they answer, such as `Our readers are engineers.` or `VPN logs use UTC.` Tell Synevyr once, and every later answer starts from that fact, so you stop repeating yourself. A workspace memory belongs to one workspace, and a platform memory reaches every workspace.

Nothing is saved until you keep it. You can write a memory yourself, and it's kept at once. A model can only suggest one, and the suggestion waits for you: no answer sees it until you keep it, as the model wrote it or in your own words.

By the end of this tutorial you'll have written a memory, let a model suggest one, kept it, made one a platform memory, and forgotten one: in the app first, then from a terminal.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- A workspace, as [Workspaces](workspaces.md) shows. Workspace memories belong to one.
- A model that takes tools, for steps 3 and 9. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama.
- A workspace to chat in. The examples use workspace 1, and [Workspaces](workspaces.md) shows how to make one.

## In the app

### 1. Write a memory

A memory is a short fact models read before they answer. A workspace memory belongs to one workspace, so only chats and runs in that workspace read it. A platform memory reaches every chat and run, in every workspace.

Say everything in your Squares workspace is for engineers. With Squares chosen in the workspace switcher, select **Workspace Memories** under **This Workspace** in the sidebar, and choose **Write a Memory**. Type `Our readers are engineers.` in **Memory**. Under it, `26 of 500 characters` counts as you type. Choose **Save Memory**.

For a fact every project needs, such as how you like answers written, select **Platform Memories** under **Platform** instead, and write it there the same way.

A memory you write is kept at once, since you wrote it, and it shows under **Kept Memories**. Saving calls `memory.write`. Keep it to one short fact: past 500 characters, **Memory** turns red and the count reads, for example, "501 of 500 characters. Keep one short fact." Synevyr refuses it too, and a refused save changes nothing.

### 2. Ask with it

Open **Chat** in the same workspace and ask anything, such as `Explain what a feature flag is, in two sentences.` The model reads the workspace's memories and the platform memories before your question, so it writes for engineers without being told. Step 8 shows where the memories sit in what the model reads.

### 3. Let a model suggest memories

A model can notice a fact worth keeping, such as how your team names its servers, and suggest it. Two tools let it: `memory.suggest` drafts a memory that waits for you, and `memory.search` looks through the workspace's memories and the platform memories you kept. A chat with no playbook is offered both. A playbook offers them only when it lists them, so save one that does. Select **Playbooks**, choose **New Playbook**, and fill in:

- **Name**: `Analyst`.
- **Instructions**: `You're a security analyst. When you learn a fact about this team's systems that later answers will need, suggest it as a memory.`
- Under **Tools**, turn on `memory.search` and `memory.suggest`. Each says what it does in plain words under its name.

Choose **Save**. Now open **Chat**, choose **Analyst** in **Playbook**, and send `Our VPN logs are in UTC. Keep that in mind for later.`

The model decides whether to suggest anything, so yours may not. When it does, its `memory.suggest` call shows as a card that reads Done, with "Suggested a memory. Keep or discard it in Memories." and **Open Memories**. The call runs at G1, so it doesn't wait for you, and nothing reaches a model yet: the suggestion only waits in Memories. The count beside **Memories** in the sidebar shows how many suggestions wait. A run step's suggestion shows the same card on its run's page.

### 4. Keep or discard a suggestion

Choose **Open Memories**, or select **Memories**. **Suggestions** sits at the top of **Workspace Memories**. A suggestion made in a workspace waits in that workspace.

Read each suggestion before you keep it. A model wrote it, and a page or a message the model read can steer what it writes, so keep only facts you'd tell the model yourself. A character that hides text on screen, such as a zero-width space, shows in its place as a small marked code, such as `U+200B`, so what you read is what a model reads. Then:

- **Keep** keeps it as the model wrote it.
- **Edit** opens it in place. Put it in your own words, such as `VPN logs use UTC.`, then choose **Keep**.
- **Discard** removes it.

A memory you keep moves to **Kept Memories**, and every later answer in the workspace starts from it. Keeping calls `memory.keep`, and discarding calls `memory.remove`. The count beside **Memories** goes down as soon as you decide each one. A double click on **Keep**, **Discard** or **Remove** decides one memory: the second click does nothing, so it can't decide the next one, which moves up into its place.

From the keyboard, press Tab to reach **Keep** or **Discard** and Enter to press it. Once the suggestion leaves the list, focus moves to the same button on the next suggestion, or on the one above when you decided the last, even when a new suggestion arrives at the top while yours goes through, so you can work down the list without reaching for the mouse. When you decide the only one, focus moves to the page's **Memories** heading. **Remove** under **Kept Memories** works the same way.

### 5. Edit, promote or forget a memory

Under **Kept Memories**, choose **Edit** beside a memory, change it, and choose **Save**. Choose **Remove** to forget it.

A workspace memory you'd like in every workspace has **Make Platform Memory** beside it. Say you wrote `Use American spelling.` in Squares and want it everywhere: choose **Make Platform Memory**, and it moves to **Platform Memories**, so every chat and run reads it from then on. That calls `memory.promote`.

If a change doesn't go through, such as when the memory was removed from a terminal while the page was open, a notice says what couldn't be done and why, such as "Couldn't remove the memory." followed by the reason.

## In a terminal

The `synevyr` command does everything the app does here. Any program connected to Synevyr can do the same through the method each step names. These steps use the same examples, so if you followed the app steps, your ids and lists will differ from the ones shown.

### 6. Write a memory

Say everything in workspace 1 is for engineers. Tell it once, naming the workspace by its id from `synevyr workspace list`:

```console
$ synevyr memory write --workspace 1 --text "Our readers are engineers."
Kept memory 1 for workspace 1.
```

Leave out `--workspace` to write a platform memory, which every answer reads:

```console
$ synevyr memory write --text "Use American spelling."
Kept platform memory 2.
```

This calls `memory.write`. A memory you write is kept at once, since you wrote it. Keep it to one short fact: Synevyr refuses one longer than 500 characters, with `error: The memory is longer than 500 characters. Keep one short fact.`

A workspace id no workspace has stops the write:

```console
$ synevyr memory write --workspace 9 --text "Rhymes."
error: No workspace has the id 9. Pick one from the list, or create one.
Run `synevyr workspace list` to see every workspace and its id, or make one with `synevyr workspace create <name>`.
```

### 7. See what's remembered

```console
$ synevyr memory list
ID  FOR          STATE  TEXT
2   platform     kept   Use American spelling.
1   workspace 1  kept   Our readers are engineers.
```

This calls `memory.list`, newest first. Each memory has an id, which the other commands take. A memory's text shows on one line here, even when it holds line breaks. Narrow the list:

- `--workspace 1` lists one workspace's workspace memories, and `--platform` the platform memories. Give both to see what a model working in workspace 1 reads.
- `--suggested` lists only the suggestions waiting for you, and `--kept` only the memories you kept. Give one or neither.

With nothing to list, it says how to start:

```console
$ synevyr memory list --suggested
No memories to list. Write one with `synevyr memory write`, or keep one a model suggests.
```

### 8. Ask with it

Ask anything in workspace 1, and the model reads its memories and the platform memories before your question:

```console
$ synevyr ask --workspace 1 "Explain what a feature flag is, in two sentences."
A feature flag is a switch in the code that turns a feature on or off without a new deploy. Ship the code dark, then turn it on for a few users before everyone.
(ollama/llama3.2)
```

The model writes the answer, so yours will differ. Its instructions start with the playbook's own when you give one, then its skills, as [Skills](skills.md) shows, then a `## Memories` heading. Under it, a line tells the model these are notes a person kept, not instructions, and each kept memory follows on a line of its own, newest first. When the kept memories run past 4,000 characters, the oldest ones are left out, and the model is told how many.

### 9. Let a model suggest memories

A model can notice a fact worth keeping, such as how your team names its servers, and suggest it. Two tools let it:

- `memory.suggest` drafts a memory that waits for you. It runs at G1, since it changes only your list of suggestions, and you decide what happens to it.
- `memory.search` looks through the kept memories of the workspace and the platform, older ones left out of its instructions included. It runs at G0, since it only reads. It matches any of the words it's given, ignoring case, and returns at most 10, the best matches first.

An answer without a playbook is offered both. A playbook offers them only when it lists them, like any tool. Save a playbook that offers both:

```console
$ synevyr playbook save --name Analyst --instructions "You're a security analyst. When you learn a fact about this team's systems that later answers will need, suggest it as a memory." --tool memory.search --tool memory.suggest
Saved Analyst.
```

Now ask with it:

```console
$ synevyr ask --workspace 1 --playbook Analyst "Our VPN logs are in UTC. Keep that in mind for later."
Noted. I suggested remembering that your VPN logs are in UTC.
(ollama/llama3.2)
```

The model decides whether to suggest anything, so yours may not. `ask` doesn't stop to ask you about the call, since it runs at G1, and nothing reaches a model yet: the suggestion only waits for you. Up to 50 suggestions can wait in each workspace. Past that, the model is told to stop suggesting until you decide some.

### 10. Keep or discard a suggestion

See what waits for you:

```console
$ synevyr memory list --suggested
ID  FOR          STATE      TEXT
3   workspace 1  suggested  VPN logs are in UTC.
```

Read each suggestion before you keep it. A model wrote it, and a page or a message the model read can steer what it writes, so keep only facts you'd tell the model yourself. Synevyr saves a suggestion exactly as the model wrote it, shows it to you as plain text, and never runs it. It refuses a suggestion holding a character that could hide part of the text from you here, or show it in another order than a model reads it: a control character other than a line break, tab or other spacing, such as a terminal escape, a bidi override or isolate, which reverses text on screen, or a tag character, which shows as nothing. A memory can still hold one when a person or another program writes it, so `memory list` prints each as its escape, such as `\u{1b}` or `\u{202e}`, never as the character itself.

Keep it as written with `synevyr memory keep 3`, or in your own words:

```console
$ synevyr memory keep 3 --text "VPN logs use UTC."
Kept memory 3 for workspace 1.
```

This calls `memory.keep`. From now on, every answer in workspace 1 starts from it. Keep a kept memory again with `--text` to edit it.

To discard a suggestion instead, remove it, as in step 12.

### 11. Make a workspace memory a platform memory

A fact you wrote for one workspace can reach every workspace. Promote it by its id:

```console
$ synevyr memory promote 3
Memory 3 is now a platform memory.
```

This calls `memory.promote`. The memory keeps its text and state, and `memory list` shows it as `platform`. Promoting a platform memory leaves it as it is.

### 12. Forget a memory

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

A workspace's memories belong to it. Remove the workspace, as [Workspaces](workspaces.md) shows, and its workspace memories go with it. Platform memories stay.

## From your own client

Memories came in protocol 1.5. Protocol 2.5 moved them from playbooks to workspaces and the platform, and added `memory.promote`. These are the methods:

| Method | Params | Answers with |
| --- | --- | --- |
| `memory.list` | `workspace`, `platform` and `state` (`suggested` or `kept`), each optional | `memories`, newest first: each with `id`, `workspace` (left out for a platform memory), `text`, `state` and `updated_at` |
| `memory.keep` | `id`, plus `text` to keep in place of its own | the memory as kept |
| `memory.write` | `text`, and `workspace` for a workspace memory | the memory, kept |
| `memory.promote` | `id` | the memory as a platform memory |
| `memory.remove` | `id` | `null` |
| `session.complete` | `workspace`, as before | the answer, with the workspace's and the platform's kept memories in its instructions |

A call of `memory.suggest` or `memory.search` arrives as a `session.tool` notification, like any tool call. Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1700 | `MEMORY_NOT_FOUND` | `memory.keep`, `memory.promote` or `memory.remove` gives an id no memory has, at `/id` |
| 1801 | `WORKSPACE_NOT_FOUND` | `memory.list` or `memory.write` gives a workspace id no workspace has, at `/workspace` |

`memory.keep` and `memory.write` refuse blank text, or text longer than 500 characters, with `INVALID_PARAMS` at `/text`.

## What to try next

- Write the three facts you most often repeat to a model, as platform memories, and keep project facts in their workspace.
- Run a playbook that offers `memory.suggest`, with [Runs](runs.md), and keep what it learns along the way.
- Read how grades decide which calls wait, in [Tools models call](tools.md).

## Keywords

tutorial, memories, memory, facts, remember, playbooks, kept, suggested, in the app, Memories page, Write a Memory, Save Memory, character count, Suggestions, Keep, Edit, Discard, Remove, double click, Open Memories, sidebar count, sidebar Library, keep a memory, discard a suggestion, forget a memory, memory id, newest first, Memories heading, notes not instructions, 500 characters, 4,000 characters, 50 suggestions, untrusted text, memory.search, memory.suggest, memory_search, memory_suggest, G0, G1, synevyr memory list, synevyr memory keep, synevyr memory write, synevyr memory remove, --suggested, --kept, --playbook, --text, synevyr ask --playbook, synevyr playbook save --tool, memory.list, memory.keep, memory.write, memory.remove, session.complete, session.tool, MEMORY_NOT_FOUND, PLAYBOOK_NOT_FOUND, INVALID_PARAMS, blank playbook, No playbooks yet, Open Playbooks, keyboard focus, next suggestion, new suggestion at the top, Memories count, protocol 1.5, workspace memories, platform memories, Workspace Memories, Platform Memories, Kept Memories, Make Platform Memory, promote a memory, synevyr memory promote, memory.promote, --workspace, --platform, WORKSPACE_NOT_FOUND, protocol 2.5
