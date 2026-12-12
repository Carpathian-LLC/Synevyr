---
covers:
  - synevyr tool list
  - synevyr tool grade
  - synevyr tool auto
  - synevyr tool decide
  - synevyr ask
  - synevyr models
  - tool.list
  - tool.grade
  - tool.auto
  - tool.decide
  - session.tool
---

# Tools models call

A tool is something a model can do besides write: read the clock, work out a sum, read what a playbook run produced, fetch a web page, suggest a fact for its playbook to remember, or keep files and run Python code in its workspace. When you ask a question, the model decides whether it needs a tool and calls it, Synevyr runs the call on your machine, and the model answers with the result in hand. Ask "What's 17.5% of 2,340?" and the model hands the sum to `math.calculate` instead of guessing at it.

Some calls only read, so they run at once. Others reach past your machine, so they wait for you to say yes first. By the end of this tutorial you'll know which is which, how to change it, how to let a tool you trust run without asking, and how to answer a call that waits: in the app first, then from a terminal.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- A model that takes tools. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama.
- A workspace to chat in. The examples use workspace 1, and [Workspaces](workspaces.md) shows how to make one.

## In the app

### 1. See the tools

Select **Toolkit**, under **Library** in the sidebar. Synevyr has these tools built in, and each has a card with its name, a line saying what it does, and its grade:

- `code.run` runs Python code the model wrote, or a `.py` file in its workspace, and gives the model what it printed. The code sees only the workspace and Python's standard library: no network, no other folder on your machine, and no way to install packages. A run stops after 30 seconds unless the model asks for up to 120.
- `command.run` runs a program installed on your computer, such as `nmap`, `dig` or `curl`, in the workspace folder, and gives the model how it ended, its exit code and what it printed. It can reach the network, so it starts at G2 and asks before each call until you set it to Auto. The model gives the program and its arguments as a list, with no shell, so pipes and wildcards don't work. A run stops after 60 seconds unless the model asks for up to 600. Every playbook starts with it turned on, and you can turn it off in the playbook's editor.
- `math.calculate` works out arithmetic, such as `(2 + 3) * 4` or `sqrt(2)`.
- `memory.search` searches the facts you kept for the playbook in use.
- `memory.suggest` suggests a fact for the playbook to remember. It waits for you to keep it.
- `memory.save` saves a fact as a workspace memory right away. The model uses it when you ask it to remember something, such as "remember that the scope is 10.0.0.0/24".
- `memory.edit` changes a memory of the model's workspace, such as one that's out of date. It can't change a platform memory. You change those under **Platform**.
- `playbook.list`, `playbook.read`, `playbook.create` and `playbook.edit` let a model look up playbooks, write a new one with its Plays, and change one. A model writes and changes playbooks only in its own workspace. It can read the ones in the Playbook Library but can't change them.
- `runs.list` lists the recent runs in the model's workspace, newest first, with each one's status and why it failed when it did.
- `runs.read_output` reads what a playbook run produced, step by step. Asked for a step the run doesn't have, it tells the model which steps there are, or that the run has none.
- `skill.create`, `skill.list` and `skill.read` let a model write a new skill when it needs one, and look up the skills you have.
- `skill.edit` lets a model improve a saved skill, such as clearer steps or a better name. A playbook that uses the skill follows a new name. Skills from Carpathian can't be changed.
- `text.encode`, `text.decode`, `text.diff`, `text.hash`, `text.regex_find`, `text.regex_replace` and `text.stats` work on text the model gives them: encode or decode it, compare two versions, hash it, find or replace a pattern, or count its words and lines.
- `time.now` reads the current date and time, in UTC and in your computer's time zone, with that zone's name, such as `America/New_York`.
- `time.add`, `time.between` and `time.convert` add a length of time to a date, work out how long it is between two dates, and show a time in another zone, such as 2:30 PM UTC in `Europe/Kyiv`.
- `units.convert` converts a number between units of the same kind, such as miles to kilometers or °F to °C.
- `web.fetch` fetches a web page and gives the model its text. An error page such as a 404 still comes back, with its code and what the code means, and so does a site that can't be reached, with what went wrong. The model writes either down as a finding and keeps going. It won't fetch an address on your machine or your private network.
- `workspace.list` lists the files in the model's workspace, with each one's size and when it last changed.
- `workspace.read` reads a text file in the workspace.
- `workspace.write` writes a text file in the workspace, replacing what the file held.

A workspace is a folder you make for one of your projects, where models keep the files they write and run the code they write, so a model can write a script in one answer and run it in the next. Every chat happens in one, and a model sees only the workspace you're chatting in. [Workspaces](workspaces.md) shows how to make one and see what's in it.

A tool from an MCP server you connected gets a card too, which names the integration it comes from under **Integration**, as [Integrations](integrations.md) shows.

A model you ask without a playbook is offered every one of them but the two memory tools, since memories belong to a playbook. A model you ask with a playbook is offered only the tools the playbook lists, as [Playbooks](playbooks.md) shows, and [Memories](memories.md) shows the memory tools at work.

A tool's level decides whether its calls ask you first. Four levels are grades, G0 to G3, which say how hard a call is to take back, and the fifth is Auto. The **Level** list on each card puts them in plain words:

- **G0 · Only reads, never asks**: nothing changes.
- **G1 · Changes this computer, can be undone, never asks**, such as a file in the model's workspace.
- **G2 · Reaches outside this computer, asks first**: other people or other systems can see it, or undoing it is costly. Fetching a page counts, since the site sees the request.
- **G3 · Can't be undone, asks first**, every time: unlike G2, no playbook or **Approve and Let It Run** skips it.
- **Auto · Never asks**, at any grade, as step 5 shows.

Select the question mark at the end of the page's opening line, **How levels work**, and a window titled **Tool levels** explains each level and the ways a call skips asking. Press Esc or select **Close** to go back to the Toolkit.

Calls at G0 and G1 run without asking. Calls at G2 and G3 wait until you approve them, unless the tool is on Auto. A tool's floor is the lowest grade it can be set to, and each of these ten starts at its floor. Three start at G1, since each changes only files on your machine: `memory.suggest` adds a suggestion to your list, which you can discard, and `workspace.write` and `code.run` change files in a workspace, which you can delete or clear. A write replaces what a file held, and Synevyr keeps no earlier copy, so raise either one to G2 if you'd rather approve each. The Toolkit gets its list from `tool.list`.

### 2. Change a tool's level

Say you'd rather approve each time a model reads the clock. On the `time.now` card, pick **G2 · Reaches outside this computer, asks first** from **Level**. It's saved as soon as you pick it, through `tool.grade`, and Synevyr keeps it across restarts. From now on a `time.now` call waits for you, like the fetch in step 3. Pick **G0** to put it back.

The grades start at the tool's floor, so `web.fetch` offers only G2 and G3, then Auto, and its card says "The lowest it can go is G2." If Synevyr turns a level down, the list turns red with the reason under it and goes back to the level the tool had.

### 3. Approve a call in Chat

Select **Chat**, pick a model, and ask for something only a web page can tell you, such as `What does the page at https://example.com say?`

The reply shows a card for each tool call the model makes. The `web.fetch` card shows the tool with **Needs you** beside it, its grade in plain words, and every argument in full, the whole address included. A character in an argument's name or value that would hide text on screen or show it in another order, such as a bidi override that turns `fdp.exe` around to read `exe.pdf`, shows in its place as a small marked code, such as `U+202E`, so the address you approve is the one the tool gets. The result and a failed call's reason show the same way. Nothing has left your machine yet. Select **Approve** to run the call, or **Decline** to keep it from running. The card then reads Running, and Done once the page is read: select **Show Result** to see what the tool gave the model. The answer goes on under the cards. When you decide from the keyboard and another call is waiting, focus moves to the same button on the next call waiting, or on the one above when you decided the last, so you can work down the calls with Enter. When none is left waiting, focus moves to the page's **Chat** heading. A double click on **Approve** or **Decline** decides one call: the second click does nothing, so it can't decide the next call, which moves up into its place. Chat sends your decision with `tool.decide`, and hears of each change in a call through `session.tool`.

A declined call reads Declined. The model hears that you declined it, and it answers without it or tells you what it needed the page for. A call that couldn't run says so on its card, such as "Couldn't run web.fetch." followed by what went wrong.

A call waits as long as it takes you to decide. Select **Stop** while it waits, or leave Chat, and the whole answer stops: the call never runs, and its card reads Stopped when you come back. A call that already ran keeps its own ending, Done or Failed, whether the answer finished or you stopped it.

You don't have to approve every call. When a model will call the same tool again and again, such as fetching one page after another, select **Approve and Let It Run** instead of **Approve**. Chat sends `tool.decide` with `standing` set: the call runs, and this chat's later calls of the same tool go ahead without asking, up to 16 of them, in this answer and the ones after it. Each of those cards reads "Ran without asking, on your standing approval."

Some calls still ask:

- A tool at G3 asks every time, unless it's on Auto, so its card has no **Approve and Let It Run**. An integration's tools start at G3. Raise a tool to G3 while the answer goes, and its next call asks again.
- A call of another tool asks the first time, as any call would.
- After 16 calls of the tool, the next one asks again. Approve it the same way for 16 more.

A standing approval lasts for this chat. Each message you send carries the chat's conversation id in `session.complete`, so an approval given in one answer still stands in the next. It's gone when you select **New Chat**, when Synevyr quits, or once you've given standing approvals in 64 other chats since you last used this one, and then the tool asks again. If the answer stops before your approval reaches the call, nothing stands. To stop a tool from asking at all, lower its grade below G2 where its floor allows, as in step 2, or put it on Auto, as in step 5.

### 4. Approve a run's call in Approvals

A model Play in a playbook run calls tools the same way a chat does. When one of its calls waits, the run waits with it, and it keeps waiting if Synevyr restarts. The count beside **Approvals** in the sidebar goes up by one, and **Approvals** shows the call's card with **Approve** and **Decline**, alongside any runs waiting for your OK. Once you decide, the count goes down at once, and keyboard focus moves to the same button on the next card waiting, as it does for a run in [Runs](runs.md). The run's page under **Runs** shows every call each step made, with its result on request, and you can decide a waiting call there too: focus moves once the page shows your decision, to the same button on the next call waiting or the one above, else to the page's heading, the playbook's name. If your decision went through but the page couldn't load the run again, it says "Couldn't reload the run." and why, and tries again every two seconds until it can, as it does whenever the page loses touch with Synevyr, such as while Synevyr restarts. If a decision doesn't go through, such as when the run moved on before it arrived, the card says so, and that note stays with that call: the next call waiting gets a clean card. **Approve and Let It Run** works on a run's call too, and lasts for the rest of that run, as [Workflows](workflows.md) shows.

### 5. Let a tool run on Auto

Say a playbook run fetches pages through the night while you're away, and you trust `web.fetch` with whatever page its model picks. On the `web.fetch` card, pick **Auto · Never asks** from **Level**. `web.fetch` reaches outside this computer, so the card asks first: "Let web.fetch run without asking? It reaches outside this computer, and it won't wait for you." Select **Set to Auto** to go ahead, or **Cancel** to keep the level it had. A tool at G0 or G1 goes on Auto as soon as you pick it, since it never asked.

It's saved through `tool.auto`, and Synevyr keeps it across restarts. From now on every `web.fetch` call runs without asking, in Chat and in runs, at any grade: G3, and a tool from an integration, included. Its card reads "Ran without asking (Auto)." Auto skips the question and nothing else:

- The tool keeps its grade, and each call is still recorded with it, so a run's page shows a G2 call that ran on Auto.
- **Stop** in Chat and **Stop Run** on a run still stop a call that's running.
- A playbook that needs an access level still won't run without it.
- A call that was already waiting when you picked Auto keeps waiting for you. Calls after it don't ask.

Only you set Auto, from the app or the `synevyr` command. Synevyr refuses it from any other program connected to it, such as an agent's harness, and no model can call it. To take a tool off Auto, pick one of its grades from **Level**, and its calls ask again from the next one.

### 6. Spot a model that takes no tools

Some models take no tools, and their server says so when Synevyr offers them. Synevyr then asks again without tools, so you still get an answer, and the answer carries a **No tools** pill. Synevyr remembers the model from then on: the **Model** list in Chat and in a playbook reads "No tools" after its name, and so does its row on the **Models** tab under **Connections**.

## In a terminal

The `synevyr` command does everything the app does here.

### 7. See the tools

```console
$ synevyr tool list
TOOL                GRADE  FLOOR  AUTO
code.run            G1     G1     off
command.run         G2     G2     off
math.calculate      G0     G0     off
memory.edit         G1     G1     off
memory.save         G1     G1     off
memory.search       G0     G0     off
memory.suggest      G1     G1     off
playbook.create     G1     G1     off
playbook.edit       G1     G1     off
playbook.list       G0     G0     off
playbook.read       G0     G0     off
runs.list           G0     G0     off
runs.read_output    G0     G0     off
skill.create        G1     G1     off
skill.edit          G1     G1     off
skill.list          G0     G0     off
skill.read          G0     G0     off
text.decode         G0     G0     off
text.diff           G0     G0     off
text.encode         G0     G0     off
text.hash           G0     G0     off
text.regex_find     G0     G0     off
text.regex_replace  G0     G0     off
text.stats          G0     G0     off
time.add            G0     G0     off
time.between        G0     G0     off
time.convert        G0     G0     off
time.now            G0     G0     off
units.convert       G0     G0     off
web.fetch           G2     G2     off
workspace.list      G0     G0     off
workspace.read      G0     G0     off
workspace.write     G1     G1     off
Calls at G2 and G3 wait for you to approve them, unless the tool is on Auto.
```

This calls `tool.list`, the same list the Toolkit shows, with each tool's grade, its floor and whether it's on Auto.

### 8. Let a model use a tool

```console
$ synevyr ask --workspace 1 --model ollama/llama3.2 "What's 17.5% of 2,340?"
17.5% of 2,340 is 409.5.
(ollama/llama3.2)
```

The model called `math.calculate`, which runs at G0, so `ask` didn't stop to ask you. This calls `session.complete`, the same as any question. Each time a call changes, from waiting to running to done, a `session.tool` notification arrives on that request with the call's id, tool, grade, arguments and status, the way each piece of the answer arrives as `session.delta`.

The model decides whether to call a tool. If it answers from what it already knows, no tool runs.

### 9. Approve a call that waits

Ask for something only a web page can tell you:

```console
$ synevyr ask --workspace 1 --model ollama/llama3.2 "What does the page at https://example.com say?"
I'll fetch the page.
web.fetch wants to run at G2 with {"url":"https://example.com"}. Allow it? [y/N] y

The page says the domain is reserved for use in documentation examples.
(ollama/llama3.2)
```

`web.fetch` runs at G2, so the call waits and `ask` shows you the tool, its grade and the exact arguments, the whole address included, before anything leaves your machine. A character that could steer your terminal or hide text, such as a terminal escape or a bidi override, prints as its escape, such as `\u{1b}` or `\u{202e}`, never as the character itself. That holds for everything `synevyr` prints that a model, a server or the daemon wrote, the answer included. A carriage return just before a line break is half of a Windows line ending, so it prints as itself and the line breaks as usual, even when the answer arrives split between the two. A carriage return anywhere else could send the cursor back over a line you've read, so it prints as `\u{d}`. Type `y` or `yes` and press Enter to run it. Anything else, or Enter alone, declines it. `ask` sends your answer with `tool.decide` while the question stays open, and the model goes on. What you type before a question shows up doesn't count as its answer.

A declined call doesn't run. The model hears that you declined it, and it answers without it or tells you what it needed the page for.

Press Ctrl-C while a call waits, and the whole question stops. The call never runs, and a last `session.tool` notification gives its status as `stopped`:

```console
$ synevyr ask --workspace 1 "What does the page at https://example.com say?"
web.fetch wants to run at G2 with {"url":"https://example.com"}. Allow it? [y/N] ^C
error: Cancelled before it finished.
```

When standard input isn't a terminal, such as in a script, there's nobody to ask, so `ask` declines every call that waits and says so:

```console
$ synevyr ask --workspace 1 "What does the page at https://example.com say?" < /dev/null
Declined web.fetch at G2 with {"url":"https://example.com"}, because there's no terminal to ask you. Run `synevyr ask` in a terminal to decide calls like it.
I can't open the page without the fetch, so I can't say what it holds.
(ollama/llama3.2)
```

A call waits as long as it takes you to decide. There's no time limit.

### 10. Raise a tool's grade

Say you'd rather approve each time a model reads the clock. Raise `time.now` to G2:

```console
$ synevyr tool grade time.now G2
time.now runs at G2 now. Its calls wait for you to approve them.
```

This calls `tool.grade`. From now on, a `time.now` call waits like the fetch in step 9. Synevyr keeps the grade you set, across restarts. The grade works in either case, so `g2` does the same.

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

### 11. Put a tool on Auto

To let a tool you trust run without asking at any grade, as in step 5, put it on Auto:

```console
$ synevyr tool auto web.fetch on
web.fetch is on Auto now. Its calls run without asking, at any grade.
```

This calls `tool.auto`. `web.fetch` keeps its grade, so `synevyr tool list` shows its row as `web.fetch  G2  G2  on`, and `ask` runs its calls without stopping to ask you. The command asks for no confirmation, since you typed what you meant. Take it off the same way, and its calls ask again:

```console
$ synevyr tool auto web.fetch off
web.fetch is off Auto now and runs at G2. Its calls wait for you to approve them.
```

`on` and `off` work in either case. Grading a tool that's on Auto keeps it on Auto, and says so: `synevyr tool grade web.fetch G3` prints `web.fetch runs at G3 now. It's on Auto, so its calls run without asking.` A name no tool has stops with the same error as `synevyr tool grade`.

### 12. Decide a call from somewhere else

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

### 13. Spot a model that takes no tools

A model that takes no tools, as in step 6, still gets you an answer, and the last line marks it:

```console
$ synevyr ask --workspace 1 --model ollama/gemma:2b "Hi"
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

## Build out a workspace from Chat

Chat can do the setup work for you. Ask in plain words, and the model uses the tools above in the workspace you picked at the top of the sidebar:

- "Make a Port Testing playbook with Plays for reading, listing and fuzzing ports." The model calls `playbook.create`, and the playbook shows up under **Playbooks** in this workspace.
- "Add a Wait for My OK Play before the fuzzing one." The model reads the playbook with `playbook.read` and changes it with `playbook.edit`.
- "Remember that the scope is 10.0.0.0/24." The model calls `memory.save`, and the fact shows up under **Workspace Memories**.
- "Write a skill for reading nmap output." The model calls `skill.create`.
- "Make the nmap skill also cover UDP scans." The model reads it with `skill.read` and changes it with `skill.edit`.
- "The scope moved to 10.0.1.0/24." The model finds the old memory with `memory.search` and changes it with `memory.edit`.

A playbook or memory the model makes lands in this workspace only. To use a playbook it made in other workspaces, open it and select **Add to Playbook Library**. Skills are shared by every workspace, so a skill the model changes is changed everywhere.

## When a model keeps calling

Before each round after its first, Synevyr tells the model how many of its 16 rounds it has used and how long it has worked, such as "You've used 3 of your 16 turns, so 13 are left. You've worked for 2 minutes." The model can plan its work around the limit instead of running into it. Before its last round, the note says tools called in it won't run, so the model answers then.

A model that keeps calling tools for 16 rounds without answering is stopped, and none of its last round's calls run:

```console
error: The model called tools for 16 rounds without answering, so it was stopped. Ask for a smaller part of the task.
```

## When a run's model gets stuck

In a playbook run, a model that hits a problem it can't get past, such as a file that isn't there or a page that won't load, can stop on its own. It calls `run.blocked` with what it tried and what blocked it, and its step stops there instead of guessing or trying the same thing again. The run fails, and its page shows the report on the step:

```text
The model stopped on a problem it couldn't get past.
What it tried: Read sales.csv in the workspace.
What blocked it: The file has no rows after the header. This month's sales would get me past it.
```

Fix what blocked it, then run the playbook again. Chat doesn't offer this tool, since you read every reply there.

## When a run's model hands off a side task

A model in a playbook run can hand a side task to a helper, such as a long search it doesn't need to watch. It calls `run.start_helper` with the task, and Synevyr starts a helper: another run in the same playbook and workspace, on the same model, that starts from the task alone. The helper works with the same tools, and its calls ask you the same way any run's do. When it finishes, its answer goes back to the model that asked, as that call's result.

1. Open **Runs** while the run works. The helper shows as its own run, with **Helper** as its Play.
2. Open the helper's run to watch its calls, or stop it. Stopping the run that started it stops the helper too.
3. Open the first run's step. The `run.start_helper` call holds the task, and its result is the helper's answer.

A helper can't start helpers of its own. The starter skill **Handing off tasks** tells a model when a helper is worth it and how to write the task, and a new playbook starts with it on.

## What to try next

- Ask a question that needs two tools, such as "How many days until the first of next month?", and watch the model read the clock and then work out the sum.
- Give a playbook a Play that fetches a page, with [Playbooks](playbooks.md), run it, and decide its call in **Approvals** or with `synevyr tool decide`.

## Keywords

tutorial, tools, skill.edit, memory.edit, improve a skill, change a memory, build out a workspace, web.fetch error page, 404, site can't be reached, recon findings, command.run, run a program, nmap, helpers, run.start_helper, side tasks, Handing off tasks, sub-agents, tool calls, models call tools, conversation, New Chat, approval lasts for the chat, local time, time zone, Toolkit, Library, Level list, How levels work, Tool levels, Auto, Set to Auto, Ran without asking (Auto), Chat, tool call card, Needs you, Approve, Decline, Show Result, Approve and Let It Run, approve once and let it run, standing approval, standing, Ran on your standing approval, run on its own, double click, Declined, Stopped, Stop, leave Chat, Approvals, Approvals count, Runs, No tools pill, Model list, Models tab, synevyr tool list, synevyr tool grade, synevyr tool auto, synevyr tool decide, synevyr ask, synevyr models, grade, G0, G1, G2, G3, floor, approve, decline, waiting call, math.calculate, memory.search, memory.suggest, memory tools, runs.read_output, time.now, web.fetch, fetch a web page, code.run, run Python, workspace.list, workspace.read, workspace.write, workspace, no tools, round limit, turns left, time worked, run.blocked, stuck model, problem report, Ctrl-C, no terminal, tool.list, tool.grade, tool.auto, tool.decide, session.tool, session.complete, run.get, run.approve, keyboard focus, next waiting call, Chat heading, decide on the run page, terminal escape, carriage return, Windows line endings
