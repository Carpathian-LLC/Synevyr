---
covers:
  - synevyr tool list
  - synevyr tool grade
  - synevyr tool decide
  - synevyr ask
  - synevyr models
  - tool.list
  - tool.grade
  - tool.decide
  - session.tool
---

# Tools models call

A tool is something a model can do besides write: read the clock, work out a sum, read what a workflow run produced, fetch a web page, suggest a fact for its playbook to remember, or keep files and run Python code in its workspace. When you ask a question, the model decides whether it needs a tool and calls it, Synevyr runs the call on your machine, and the model answers with the result in hand. Ask "What's 17.5% of 2,340?" and the model hands the sum to `math.calculate` instead of guessing at it.

Some calls only read, so they run at once. Others reach past your machine, so they wait for you to say yes first. By the end of this tutorial you'll know which is which, how to change it, and how to answer a call that waits: in the app first, then from a terminal.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- A model that takes tools. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama.

## In the app

### 1. See the tools

Select **Toolkit**, under **Library** in the sidebar. Synevyr has these ten tools built in, and each has a card with its name, a line saying what it does, and its grade:

- `code.run` runs Python code the model wrote, or a `.py` file in its workspace, and gives the model what it printed. The code sees only the workspace and Python's standard library: no network, no other folder on your machine, and no way to install packages. A run stops after 30 seconds unless the model asks for up to 120.
- `math.calculate` works out arithmetic, such as `(2 + 3) * 4` or `sqrt(2)`.
- `memory.search` searches the facts you kept for the playbook in use.
- `memory.suggest` suggests a fact for the playbook to remember. It waits for you to keep it.
- `runs.read_output` reads what a workflow run produced, step by step. Asked for a step the run doesn't have, it tells the model which steps there are, or that the run has none.
- `time.now` reads the current date and time, in UTC.
- `web.fetch` fetches a web page and gives the model its text. It won't fetch an address on your machine or your private network.
- `workspace.list` lists the files in the model's workspace, with each one's size and when it last changed.
- `workspace.read` reads a text file in the workspace.
- `workspace.write` writes a text file in the workspace, replacing what the file held.

A workspace is a folder Synevyr keeps for the files models write and the code they run, so a model can write a script in one answer and run it in the next. Each playbook has its own, and answers with no playbook share a general one. [Workspaces](workspaces.md) shows how to see what's in them and clear them out.

A tool from an MCP server you connected gets a card too, which names the integration it comes from under **Integration**, as [Integrations](integrations.md) shows.

A model you ask without a playbook is offered every one of them but the two memory tools, since memories belong to a playbook. A model you ask with a playbook is offered only the tools the playbook lists, as [Playbooks](playbooks.md) shows, and [Memories](memories.md) shows the memory tools at work.

A tool's grade says how hard its call is to take back. The **Grade** list on each card puts it in plain words:

- **G0**, Runs at once, only reads: nothing changes.
- **G1**, Runs at once, makes a change on your machine you can undo.
- **G2**, Asks you first, reaches outside your machine: other people or other systems can see it, or undoing it is costly. Fetching a page counts, since the site sees the request.
- **G3**, Asks you first, can't be undone.

Calls at G0 and G1 run without asking. Calls at G2 and G3 wait until you approve them. A tool's floor is the lowest grade it can be set to, and each of these ten starts at its floor. Three start at G1, since each changes only files on your machine: `memory.suggest` adds a suggestion to your list, which you can discard, and `workspace.write` and `code.run` change files in a workspace, which you can delete or clear. A write replaces what a file held, and Synevyr keeps no earlier copy, so raise either one to G2 if you'd rather approve each. The Toolkit gets its list from `tool.list`.

### 2. Change a tool's grade

Say you'd rather approve each time a model reads the clock. On the `time.now` card, pick **G2 · Asks you first, reaches outside your machine** from **Grade**. It's saved as soon as you pick it, through `tool.grade`, and Synevyr keeps it across restarts. From now on a `time.now` call waits for you, like the fetch in step 3. Pick **G0** to put it back.

The list starts at the tool's floor, so `web.fetch` offers only G2 and G3, and its card says "The lowest it can go is G2." If Synevyr turns a grade down, the list turns red with the reason under it and goes back to the grade the tool had.

### 3. Approve a call in Chat

Select **Chat**, pick a model, and ask for something only a web page can tell you, such as `What does the page at https://example.com say?`

The reply shows a card for each tool call the model makes. The `web.fetch` card shows the tool with **Needs you** beside it, its grade in plain words, and every argument in full, the whole address included. A character in an argument's name or value that would hide text on screen or show it in another order, such as a bidi override that turns `fdp.exe` around to read `exe.pdf`, shows in its place as a small marked code, such as `U+202E`, so the address you approve is the one the tool gets. The result and a failed call's reason show the same way. Nothing has left your machine yet. Select **Approve** to run the call, or **Decline** to keep it from running. The card then reads Running, and Done once the page is read: select **Show Result** to see what the tool gave the model. The answer goes on under the cards. When you decide from the keyboard and another call is waiting, focus moves to the same button on the next call waiting, or on the one above when you decided the last, so you can work down the calls with Enter. When none is left waiting, focus moves to the page's **Chat** heading. A double click on **Approve** or **Decline** decides one call: the second click does nothing, so it can't decide the next call, which moves up into its place. Chat sends your decision with `tool.decide`, and hears of each change in a call through `session.tool`.

A declined call reads Declined. The model hears that you declined it, and it answers without it or tells you what it needed the page for. A call that couldn't run says so on its card, such as "Couldn't run web.fetch." followed by what went wrong.

A call waits as long as it takes you to decide. Select **Stop** while it waits, or leave Chat, and the whole answer stops: the call never runs, and its card reads Stopped when you come back. A call that already ran keeps its own ending, Done or Failed, whether the answer finished or you stopped it.

You don't have to approve every call. When a model will call the same tool again and again, such as fetching one page after another, select **Approve and Let It Run** instead of **Approve**. Chat sends `tool.decide` with `standing` set: the call runs, and this answer's later calls of the same tool go ahead without asking, up to 16 of them. Each of those cards reads **Ran on your standing approval**.

Some calls still ask:

- A tool at G3 asks every time, so its card has no **Approve and Let It Run**. An integration's tools start at G3. Raise a tool to G3 while the answer goes, and its next call asks again.
- A call of another tool asks the first time, as any call would.
- After 16 calls of the tool, the next one asks again. Approve it the same way for 16 more.

A standing approval lasts only for this answer. It's gone when the answer finishes, when you select **Stop** or leave Chat, or when Synevyr quits, so your next message asks again. If the answer stops before your approval reaches the call, nothing stands. To stop a tool from asking at all, lower its grade below G2 where its floor allows, as in step 2.

### 4. Approve a run's call in Approvals

A model step in a workflow calls tools the same way a chat does. When one of its calls waits, the run waits with it, and it keeps waiting if Synevyr restarts. The count beside **Approvals** in the sidebar goes up by one, and **Approvals** shows the call's card with **Approve** and **Decline**, alongside any approval steps that are waiting. Once you decide, the count goes down at once, and keyboard focus moves to the same button on the next card waiting, as it does for an approval step in [Workflows](workflows.md). The run's page under **Runs** shows every call each step made, with its result on request, and you can decide a waiting call there too: focus moves once the page shows your decision, to the same button on the next call waiting or the one above, else to the page's heading, the workflow's name. If your decision went through but the page couldn't load the run again, it says "Couldn't reload the run." and why, and tries again every two seconds until it can, as it does whenever the page loses touch with Synevyr, such as while Synevyr restarts. If a decision doesn't go through, such as when the run moved on before it arrived, the card says so, and that note stays with that call: the next call waiting gets a clean card. **Approve and Let It Run** works on a run's call too, and lasts for the rest of that run, as [Workflows](workflows.md) shows.

### 5. Spot a model that takes no tools

Some models take no tools, and their server says so when Synevyr offers them. Synevyr then asks again without tools, so you still get an answer, and the answer carries a **No tools** pill. Synevyr remembers the model from then on: the **Model** list in Chat and in a workflow step reads "No tools" after its name, and so does its row on the **Models** tab under **Connections**.

## In a terminal

The `synevyr` command does everything the app does here.

### 6. See the tools

```console
$ synevyr tool list
TOOL              GRADE  FLOOR
code.run          G1     G1
math.calculate    G0     G0
memory.search     G0     G0
memory.suggest    G1     G1
runs.read_output  G0     G0
time.now          G0     G0
web.fetch         G2     G2
workspace.list    G0     G0
workspace.read    G0     G0
workspace.write   G1     G1
Calls at G2 and G3 wait for you to approve them.
```

This calls `tool.list`, the same list the Toolkit shows, with each tool's grade and floor.

### 7. Let a model use a tool

```console
$ synevyr ask --model ollama/llama3.2 "What's 17.5% of 2,340?"
17.5% of 2,340 is 409.5.
(ollama/llama3.2)
```

The model called `math.calculate`, which runs at G0, so `ask` didn't stop to ask you. This calls `session.complete`, the same as any question. Each time a call changes, from waiting to running to done, a `session.tool` notification arrives on that request with the call's id, tool, grade, arguments and status, the way each piece of the answer arrives as `session.delta`.

The model decides whether to call a tool. If it answers from what it already knows, no tool runs.

### 8. Approve a call that waits

Ask for something only a web page can tell you:

```console
$ synevyr ask --model ollama/llama3.2 "What does the page at https://example.com say?"
I'll fetch the page.
web.fetch wants to run at G2 with {"url":"https://example.com"}. Allow it? [y/N] y

The page says the domain is reserved for use in documentation examples.
(ollama/llama3.2)
```

`web.fetch` runs at G2, so the call waits and `ask` shows you the tool, its grade and the exact arguments, the whole address included, before anything leaves your machine. A character that could steer your terminal or hide text, such as a terminal escape or a bidi override, prints as its escape, such as `\u{1b}` or `\u{202e}`, never as the character itself. That holds for everything `synevyr` prints that a model, a server or the daemon wrote, the answer included. A carriage return just before a line break is half of a Windows line ending, so it prints as itself and the line breaks as usual, even when the answer arrives split between the two. A carriage return anywhere else could send the cursor back over a line you've read, so it prints as `\u{d}`. Type `y` or `yes` and press Enter to run it. Anything else, or Enter alone, declines it. `ask` sends your answer with `tool.decide` while the question stays open, and the model goes on. What you type before a question shows up doesn't count as its answer.

A declined call doesn't run. The model hears that you declined it, and it answers without it or tells you what it needed the page for.

Press Ctrl-C while a call waits, and the whole question stops. The call never runs, and a last `session.tool` notification gives its status as `stopped`:

```console
$ synevyr ask "What does the page at https://example.com say?"
web.fetch wants to run at G2 with {"url":"https://example.com"}. Allow it? [y/N] ^C
error: Cancelled before it finished.
```

When standard input isn't a terminal, such as in a script, there's nobody to ask, so `ask` declines every call that waits and says so:

```console
$ synevyr ask "What does the page at https://example.com say?" < /dev/null
Declined web.fetch at G2 with {"url":"https://example.com"}, because there's no terminal to ask you. Run `synevyr ask` in a terminal to decide calls like it.
I can't open the page without the fetch, so I can't say what it holds.
(ollama/llama3.2)
```

A call waits as long as it takes you to decide. There's no time limit.

### 9. Raise a tool's grade

Say you'd rather approve each time a model reads the clock. Raise `time.now` to G2:

```console
$ synevyr tool grade time.now G2
time.now runs at G2 now. Its calls wait for you to approve them.
```

This calls `tool.grade`. From now on, a `time.now` call waits like the fetch in step 8. Synevyr keeps the grade you set, across restarts. The grade works in either case, so `g2` does the same.

Put it back the same way:

```console
$ synevyr tool grade time.now G0
time.now runs at G0 now. Its calls run without asking.
```

A grade can go up from the floor and back down to it, never below. Lowering `web.fetch` so it runs without asking stops like this:

```console
$ synevyr tool grade web.fetch G1
error: web.fetch can't run below G2, the grade it starts at.
Run `synevyr tool list` to see each tool's floor.
```

A name no tool has stops with `error: There's no tool named` and the name, and the line under it points you to `synevyr tool list`.

A tool from an MCP server you connected doesn't start at its floor. It starts at G3 and can go down to G1, as [Integrations](integrations.md) shows.

### 10. Decide a call from somewhere else

A call that waits in a run, as in step 4, can be decided from a terminal too. Any program connected to Synevyr can see the call's id: a chat gets it in `session.tool`, and `run.get` lists every call a run's model step made. Give that id to `synevyr tool decide`:

```console
$ synevyr tool decide r12-1-0-0 --approve
Approved the web.fetch call r12-1-0-0.
```

This calls `tool.decide`, and it answers once the call is running. Use `--decline` to decline it instead; you have to give one of the two. `run.approve` decides a run's waiting call too, the same way it decides an approval step.

A call can be decided only once, while it waits. Deciding it again, or after its chat or run stopped, fails:

```console
$ synevyr tool decide r12-1-0-0 --decline
error: No tool call r12-1-0-0 is waiting for a decision. It was decided already, or its chat or run stopped.
```

### 11. Spot a model that takes no tools

A model that takes no tools, as in step 5, still gets you an answer, and the last line marks it:

```console
$ synevyr ask --model ollama/gemma:2b "Hi"
Hi! How can I help?
(ollama/gemma:2b, no tools)
```

Synevyr remembers the model from then on, and `synevyr models` marks it too:

```console
$ synevyr models
ollama/gemma:2b (no tools)
ollama/llama3.2
```

Synevyr never works around this by describing the tools in the prompt. Ask a model that takes tools when you need one. The mark lasts until you remove the model's provider.

## When a model keeps calling

A model that keeps calling tools for 16 rounds without answering is stopped, and none of its last round's calls run:

```console
error: The model called tools for 16 rounds without answering, so it was stopped. Ask for a smaller part of the task.
```

## What to try next

- Ask a question that needs two tools, such as "How many days until the first of next month?", and watch the model read the clock and then work out the sum.
- Build a workflow whose model step fetches a page, with [Workflows](workflows.md), and decide its call in **Approvals** or with `synevyr tool decide`.

## Keywords

tutorial, tools, tool calls, models call tools, Toolkit, Library, Grade list, Chat, tool call card, Needs you, Approve, Decline, Show Result, Approve and Let It Run, approve once and let it run, standing approval, standing, Ran on your standing approval, run on its own, double click, Declined, Stopped, Stop, leave Chat, Approvals, Approvals count, Runs, No tools pill, Model list, Models tab, synevyr tool list, synevyr tool grade, synevyr tool decide, synevyr ask, synevyr models, grade, G0, G1, G2, G3, floor, approve, decline, waiting call, math.calculate, memory.search, memory.suggest, memory tools, runs.read_output, time.now, web.fetch, fetch a web page, code.run, run Python, workspace.list, workspace.read, workspace.write, workspace, no tools, round limit, Ctrl-C, no terminal, tool.list, tool.grade, tool.decide, session.tool, session.complete, run.get, run.approve, keyboard focus, next waiting call, Chat heading, decide on the run page, terminal escape, carriage return, Windows line endings
