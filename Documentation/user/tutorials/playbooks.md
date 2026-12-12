---
covers:
  - synevyr playbook list
  - synevyr playbook show
  - synevyr playbook save
  - synevyr playbook run
  - synevyr playbook remove
  - synevyr playbook copy
  - synevyr playbook update
  - synevyr ask --playbook
  - playbook.list
  - playbook.save
  - playbook.run
  - playbook.remove
  - playbook.copy
  - playbook.update
  - session.complete
  - playbook.suggest
  - suggestion.list
  - suggestion.keep
  - suggestion.discard
---

# Playbooks

A playbook is a role a model takes on. It holds what the model is told first, the skills it follows, the only tools it's offered, which of those tools run without waiting for you, and, if you like, the model to ask. Ask the Researcher `What does the page at https://example.com say?` and the model is told to answer from sources and cite them, it follows skills such as Source checking and Source citing, it's offered only `web.fetch`, `time.now` and `math.calculate`, and its fetch runs without stopping to ask you.

A playbook is also a book on one topic, and its parts are Plays. A Port Testing playbook could hold the Plays Read ports, Wait for my OK and Fuzz ports. Run the playbook and its Plays run in order, or run one Play alone. Each Play starts from the answer of the one before it, so Read ports' list of open ports is what Fuzz ports works from. The run happens in the workspace you have open, so a file one Play saves there is a file the next Play can read. A Play is work the model does from its own instructions, or a stop that waits for your OK. You decide which Plays run automatically, so they go on without stopping for you, as step 7 shows. Every starter comes with its Plays filled in, and step 6 shows how to add your own. To run one playbook after another, join them in a [workflow](workflows.md).

Synevyr comes with 12 starter playbooks, each filed under a category, the group it's listed under:

| Category | Starters |
| --- | --- |
| Research | Researcher, Fact checker, Comparison analyst |
| Writing | Writer, Summarizer, Technical writer, Report writer, Executive summary writer, Remediation planner |
| Data | Data analyst, Query writer, Spreadsheet helper |

Playbooks for Defense and Security Testing come from Carpathian once it grants you the level they need. [Your Carpathian account](carpathian-account.md) shows how. Until then they don't show up anywhere in the app.

This tutorial uses two of the starters:

- **Writer** drafts, edits and tightens writing for the reader you name. It includes four skills, starting with Plain language, and offers no tools.
- **Researcher** answers from pages it reads and cites each one. It includes six skills, starting with Source checking and Source citing. It offers `web.fetch`, `time.now` and `math.calculate`, and pre-authorizes `web.fetch`, so its fetches run without asking you.

Every starter includes at least one skill and offers only the tools its job needs. Three read only public sources, so they pre-authorize `web.fetch`: Researcher, Fact checker and Comparison analyst. Every other starter's fetch waits for you.

Report writer, Executive summary writer and Remediation planner, under Writing, help you write up authorized security testing. They read results you paste or a run's output, and keep to systems you own or have written permission to test.

Each starter's Plays follow one pattern. The first Play reads what you sent and writes a plan, such as an outline, a claim list or a search plan. It doesn't stop to ask you questions: where your request leaves something out, it makes the likeliest choice and lists it under Assumptions. Then the run waits for your OK, so you can check the plan, correct it with a note to the model, or stop the run. The Plays after that do the work:

| Starter | Plays |
| --- | --- |
| Researcher | Plan the Search, Check the Plan, Read the Sources, Write the Answer |
| Fact checker | Break Into Claims, Check the Claim List, Find the Evidence, Give the Verdicts |
| Comparison analyst | Set the Criteria, Check the Criteria, Gather the Facts, Score and Recommend |
| Writer | Plan the Piece, Check the Plan, Write the Draft, Edit for the Reader |
| Summarizer | Pull Out the Key Points, Check the Key Points, Write the Summary, Check the Summary |
| Technical writer | Outline the Guide, Check the Outline, Write the Guide, Test the Steps |
| Report writer | Sort the Findings, Check the Findings, Write the Report, Check the Report |
| Executive summary writer | Gather the Findings, Check the Actions, Write the Summary, Read as a Leader |
| Remediation planner | Group the Fixes, Check the Groups, Set Owners and Dates |
| Data analyst | Look Over the Data, Check the Plan, Run the Analysis, Report the Findings |
| Query writer | Plan the Query, Check the Plan, Write the Query, Review the Query |
| Spreadsheet helper | Map the Sheet, Check the Layout, Build the Formulas, Test the Formulas |

The second Play in each row is the one that waits for your OK. Ask a starter in Chat and it answers in one go, without its Plays. Run it as a playbook, as step 8 shows, when you want it to work through them.

Synevyr adds the starters the first time it starts. Edit or delete one and it stays that way, since Synevyr never puts a starter back. A playbook you saved before a starter came along keeps its name and what it says: Synevyr skips the starter that would share its name.

By the end of this tutorial you'll have asked with a playbook, saved one of your own, given it Plays and run them, edited it and removed it.

You need:

- Synevyr running, with at least one provider connected. [Your first answer through Synevyr](first-answer.md) walks through both from a terminal.
- A workspace to chat in. The examples use workspace 1, and [Workspaces](workspaces.md) shows how to make one.
- A model that takes tools, for Researcher. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama. [Tools models call](tools.md) explains tools, grades and approvals.

Each step shows the Synevyr app first, then the same thing with the `synevyr` command, so you can follow either one. Any program connected to Synevyr can do the same through the method each step names.

## 1. See the playbooks

See every playbook, so you know which roles you can ask with.

In the app, choose **Playbooks** under Library in the sidebar. The page groups playbooks under a heading for each category, such as **Research** and **Writing**, in alphabetical order whatever their case, with the ones you saved with no category last under **No Category**. When no playbook has a category, it lists them with no headings. When one does, a row of chips above the list reads **All**, then each category in use, then **No Category**, each with how many playbooks it holds. The chosen chip is blue. The row stays on one line, and if it's wider than the window you can scroll it sideways. Choose **Research** and only the Research playbooks show; choose **All** to see every one again. The page keeps your choice while the app is open, so it's still chosen when you come back from editing a playbook. Each playbook takes one line, with its name and how many Plays it holds, such as **3 Plays**. A playbook in a category that needs a Carpathian level you don't hold, such as Security Testing, shows a lock and **Request Access**; [Your Carpathian account](carpathian-account.md) walks through applying.

From a terminal, `synevyr playbook list` lists every playbook by category, the categories in alphabetical order and the playbooks you saved with no category last, under `none`. Add `--category` to see one category, or `--category none` for the ones with no category. Its case doesn't matter:

```console
$ synevyr playbook list --category research
CATEGORY  NAME                TOOLS  PLAYS  DESCRIPTION
Research  Comparison analyst  3      4      Compares options against the criteria that matter to the person.
Research  Fact checker        2      4      Checks a claim against sources and gives a verdict with the evidence.
Research  Researcher          3      4      Answers from sources it reads, and cites each one.
```

This calls `playbook.list`, and the CLI picks out the category. TOOLS counts the tools each playbook offers, and PLAYS counts its Plays. A category no playbook is in says so, and points you to the full list:

```console
$ synevyr playbook list --category Poetry
No playbooks in the category Poetry. Run `synevyr playbook list` to see every playbook.
```

## 2. Look at one in full

Before you ask with a playbook, see what it tells the model and what it lets the model do.

In the app, choose **Edit** on the Researcher's card. Its page holds its name, what it's for, its instructions and its model. Under **Tools**, every tool Synevyr has is listed with its grade in plain words, such as `G2 · Asks you first, reaches outside your machine`. The switches that are on are the tools it offers, and **Pre-authorize** under `web.fetch` is on. Choose **Back** to leave it as it is.

From a terminal:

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

- **Category** is the group it's listed under, or `none`.
- **Skills** aren't chosen here. Each answer lists every skill your level allows, and the model reads the ones that fit the task. [Skills](skills.md) shows how to write your own.
- **Tools** are the only tools the model is offered. The model can't call a tool the playbook leaves out.
- **Pre-authorized** tools run without waiting for you, even at G2, up to 16 calls of each in one answer. A playbook never covers a call at G3: it waits for you unless you put its tool on Auto in **Toolkit**.
- **Model** is the model to ask when you don't name one. `not set` means the usual rule: the model you name, or the only one connected.
- **Plays** are its parts, in the order they run, or `none`.
- The text under the blank line is the playbook's instructions. The model reads them first, before your question.

`show` finds the playbook in the list from `playbook.list`, so a name that isn't there stops with `error: No playbook is called` and the name.

## 3. Ask with a playbook

Ask the Writer to tighten a sentence. Its instructions shape the answer, and it offers no tools, so any model works.

In the app, open **Chat**. Beside **Model** is **Playbook**, set to No playbook. It lists the playbooks in this workspace. Choose **Writer**, and its description shows under the picker. Then send `Tighten this for my team: We are writing to let you know that the meeting has been moved to Thursday.` The Writer stays chosen for the rest of the chat, until you pick another or No playbook. A playbook that sets a model of its own picks that model in **Model** when you choose it, and you can still choose another.

From a terminal:

```console
$ synevyr ask --workspace 1 --playbook Writer "Tighten this for my team: We are writing to let you know that the meeting has been moved to Thursday."
The meeting moves to Thursday.

What changed:
- Cut the opening, since your team only needs the news.
(ollama/llama3.2)
```

This calls `session.complete` with `"playbook": "Writer"`. The Writer's instructions go first, as the model's instructions, then your question. The model writes the answer, so yours will differ.

A name no playbook has stops before any model is asked. In the app that happens when a playbook is removed while you have it chosen: **Playbook** turns red with the reason under it, and your message goes back in the box, unsent. From a terminal:

```console
$ synevyr ask --workspace 1 --playbook Poet "Write me a haiku."
error: No playbook is called Poet. Pick one from the playbook list.
Run `synevyr playbook list` to see every playbook.
```

## 4. Let the Researcher fetch without asking

In [Tools models call](tools.md), a `web.fetch` call stops and asks you first, because it runs at G2. The Researcher pre-authorizes it, so the same question runs straight through.

In the app, choose **Researcher** in **Playbook** and send `What does the page at https://example.com say?` The fetch shows in the reply as a call that ran, and no Approve or Decline buttons wait for you. Its card reads **Ran without asking, pre-authorized by the Researcher playbook.**, here and on a run's page, so you can always tell which playbook let a call through.

From a terminal:

```console
$ synevyr ask --workspace 1 --playbook Researcher "What does the page at https://example.com say?"
The page says the domain is reserved for use in documentation examples (https://example.com).

Sources:
- https://example.com
(ollama/llama3.2)
```

No `Allow it? [y/N]` question shows up. Ask the same with a playbook that offers `web.fetch` but doesn't pre-authorize it, and the fetch waits for you.

A pre-authorization has a limit, so a model stuck in a loop can't run a tool without end. In one answer, up to 16 calls of each pre-authorized tool run without asking you, enough for a call in every round the answer may take. A call past that waits for you like any other.

Raise `web.fetch` to G3, in **Toolkit** in the app or with `synevyr tool grade web.fetch G3`, and the Researcher's fetches wait again: a playbook never pre-authorizes a call at G3. The Researcher keeps its pre-authorization all the same. Open it in the app and `web.fetch` shows `Runs at G3, and a playbook can't pre-authorize a tool at G3. This playbook's pre-authorization is kept and works again once the tool is below G3.` in place of the **Pre-authorize** switch, and saving the playbook keeps it. Put `web.fetch` back at G2 the same way, and the Researcher's fetches run straight through again. To drop the pre-authorization while the tool is at G3, turn the tool off and save.

A playbook with tools needs a model that can call them. Synevyr never works around a model that can't, so it stops instead. In the app, **Model** turns red with the reason under it, and your message goes back in the box, unsent, so you can pick another model and send it again. From a terminal:

```console
$ synevyr ask --workspace 1 --model ollama/gemma:2b --playbook Researcher "What's on example.com?"
error: gemma:2b can't call tools, and the Researcher playbook works with tools. Pick a model that can call tools.
Choose another with --model. `synevyr models` marks each one that can't call tools.
```

The Writer works with any model, since it offers no tools.

## 5. Save your own playbook

Say you often ask for sums worked through step by step. Save a role for it.

In the app, choose **New Playbook** on the Playbooks page, then:

1. Type `Analyst` in **Name** and `Works through numbers step by step.` in **What it's for (optional)**.
2. Type `Data` in **Category (optional)**, the heading the Playbooks page lists it under. The categories your playbooks already use show as buttons under the field, so choosing **Data** fills it in spelled the way the others are. Leave it blank and the playbook goes under **No Category**.
3. Type `You're an analyst. Show your working, then give the answer on a line of its own.` in **Instructions**.
4. Leave **Model** at Any model, or choose the model to ask when no one names one.
5. Under **Tools**, turn on `math.calculate` and `time.now`. A tool that's on shows **Pre-authorize** under it; turn that on for a tool whose calls should run without waiting for you. Its hint reads `While this playbook works, this tool's calls run without asking you, even at G2, up to 16 in one answer. A call past that waits for you.` A tool at G3 shows `Runs at G3, and a playbook can't pre-authorize a tool at G3.` instead.
6. Choose **Save**. You're back on Playbooks, with Analyst's card under **Data**.

From a terminal:

```console
$ synevyr playbook save --name Analyst --description "Works through numbers step by step." --category Data --instructions "You're an analyst. Show your working, then give the answer on a line of its own." --tool math.calculate --tool time.now
Saved Analyst.
```

This calls `playbook.save`. The flags:

- `--name` and `--instructions` are required.
- `--description` is one line on what it's for.
- `--category` is the group it's listed under, such as `Data` or one of your own. Leave it out and it's listed under `none`. A category runs to one line, so one with a line break or tab stops the save with `error: The category has a line break, tab or other hidden character. Use one line of text.`
- `--skill` includes a skill from `synevyr skill list`. Repeat it for each skill, in the order the model reads them. A name no skill has stops the save with `error: No skill is called` and the name.
- `--tool` adds a tool the model is offered, from `synevyr tool list`. Repeat it for each tool. Leave it out and the model is offered no tools.
- `--preauthorize` names one of those tools whose calls run without waiting for you. Repeat it for each tool.
- `--model` sets the model to ask when you don't name one, such as `ollama/llama3.2`.

Now ask with it, by choosing Analyst in Chat, or from a terminal:

```console
$ synevyr ask --workspace 1 --playbook Analyst "What's 17.5% of 2,340?"
17.5% is 0.175, and 0.175 times 2,340 is 409.5.

409.5
(ollama/llama3.2)
```

Synevyr checks a playbook before it saves it, and a refused save changes nothing. In the app, the field it's about turns red with the reason under it, and typing in it or switching the tool clears the mark. From a terminal, the reason starts with `error:`:

- A tool no one can call stops with `error: There's no tool named` and the name, and the line under it points you to `synevyr tool list`. So does an integration's tool when its integration is removed while the save runs.
- A blank tool name, such as `--tool ""`, stops with `error: Every tool the playbook offers needs a name.` A blank `--preauthorize` stops with `error: Every tool the playbook pre-authorizes needs a name.`
- Pre-authorizing a tool you didn't add with `--tool` stops with `error: web.fetch isn't one of the playbook's tools. Add it to the tools first.`
- Pre-authorizing a tool that runs at G3 stops with `error: web.fetch runs at G3, and a playbook can't pre-authorize a tool at G3.` Editing a playbook that pre-authorized the tool before it was raised to G3 keeps that pre-authorization instead, as step 4 shows.
- A name another playbook has stops too, so saving never replaces a playbook by accident:

```console
$ synevyr playbook save --name Writer --instructions "Write."
error: A playbook called Writer is already saved. Choose another name.
Choose another name with --name, or edit the saved one with --replaces <name>.
```

## 6. Put Plays in a playbook

Give a playbook its parts, so one run can go through a whole job in order. This step makes Port Testing, with a Play that reads ports, a stop for your OK, and a Play that fuzzes them. Test only machines you own or have written permission to test.

In the app, open a playbook from **Playbooks**, or choose **New Playbook**, and scroll to **Plays**:

1. Choose **Add a Play**. A card called **Play 1** shows up, with **Name** and **Instructions**. Type `Read ports` in **Name** and `List the open ports.` in **Instructions**. The model reads the playbook's instructions first, then these.
2. Choose **Add a Wait for My OK**. Its **Name** reads `Wait for my OK`. When a run gets here, it stops until you give your OK, and saying no ends it.
3. Choose **Add a Play** again, type `Fuzz ports` in **Name** and `Send odd input to each open port.` in **Instructions**.
4. **Move up** and **Move down** on each card change the order. **Remove Play** takes one out.
5. Choose **Save**.

From a terminal, give each Play with `--play`, in order. Write a Play as `model:NAME:INSTRUCTIONS` or `approval:NAME`. Step 11 covers the third form, `review:NAME`:

```console
$ synevyr playbook save --name "Port Testing" --instructions "Test ports on the lab machine." --play "model:Read ports:List the open ports." --play "approval:Wait for my OK" --play "model:Fuzz ports:Send odd input to each open port."
Saved Port Testing.
$ synevyr playbook show "Port Testing"
Name            Port Testing
Description     none
Category        none
Skills          none
Tools           none
Pre-authorized  none
Model           not set
Plays           Read ports, Wait for my OK (waits for your OK), Fuzz ports

Test ports on the lab machine.
```

This calls `playbook.save` with the Plays in `plays`. Each save sends every Play, so give them all each time, as with tools. A `--play` in another form stops with `error: Write a Play as model:NAME:INSTRUCTIONS, approval:NAME or review:NAME.` The save also stops when:

- Two Plays have one name: `error: Two Plays are called Fuzz ports. Give each its own name.`
- A model Play has no instructions, such as `--play "model:Scan:"`: `error: Scan needs instructions for the model.`

A Play works inside its playbook, with that playbook's instructions and tools. When one part of a job needs another playbook, join the two in a [workflow](workflows.md).

## 7. Choose which Plays run automatically

A Play that runs automatically doesn't stop for you. A Wait for my OK passes on its own, and a model Play runs every tool call without asking, at every grade, G3 included. Every Play starts off, and you decide which ones to turn on. Say you test your own lab machine every night and want the whole run to go on while you sleep: turn it on for each Play.

In the app, open Port Testing. Each Play's card has a **Run Automatically** switch. Turn it on for **Read ports**, and its hint reads `Its tool calls run without asking you.` On **Wait for my OK** the hint reads `It passes without waiting for you.` Choose **Save**.

From a terminal, name each Play that runs automatically with `--automatic-play`, next to the `--play` that gives it:

```console
$ synevyr playbook save --replaces "Port Testing" --name "Port Testing" --instructions "Test ports on the lab machine." --play "model:Read ports:List the open ports." --play "approval:Wait for my OK" --play "model:Fuzz ports:Send odd input to each open port." --automatic-play "Read ports"
Saved Port Testing.
$ synevyr playbook show "Port Testing"
...
Plays           Read ports (runs automatically), Wait for my OK (waits for your OK), Fuzz ports
```

A name no `--play` gives stops with `error: No --play is called Scan. Name one of the Plays you gave.` You can also turn Plays on for one run only, without saving it, as the next step shows. **Stop** still stops a run that goes automatically, at any point.

## 8. Run a playbook or one Play

Run all of Port Testing, or only the Play you need.

In the app, open **Runs** and choose **New Run**. Pick **Port Testing** in the row of choices. A map of its Plays opens, in the order they run. **Plays** starts at **Every Play**, which runs them in order; pick one Play there to run it alone. Under the map is **Input**, what the first Play works on, such as `the lab machine at 10.0.0.5`. The playbook editor has no run button, so every run starts from the Runs page.

Each Play's box on the map has a **Runs on Its Own** switch, so you can let it go without stopping this time only. A Play saved to run automatically shows **Always Runs on Its Own**, already on. **Run Without Stopping** turns every switch on at once. A run of one Play shows only that Play's box and switch.

Choose **Start Run** and the run's page opens. The run works in the workspace chosen at the top of the sidebar. When it reaches Wait for my OK, it waits on **Approvals** until you choose, unless that Play runs automatically.

From a terminal, name the workspace and give the input. Add `--automatic` to run every Play automatically, or `--automatic-play` with a Play's name for each one you pick:

```console
$ synevyr playbook run "Port Testing" --workspace 1 the lab machine at 10.0.0.5
Started run 1 of Port Testing. Follow it, and give your OK when it asks, on the Runs page.
$ synevyr playbook run "Port Testing" --play "Fuzz ports" --workspace 1 the lab machine at 10.0.0.5
Started run 2 of Fuzz ports in Port Testing. Follow it, and give your OK when it asks, on the Runs page.
$ synevyr playbook run "Port Testing" --automatic --workspace 1 the lab machine at 10.0.0.5
Started run 3 of Port Testing. Follow it, and give your OK when it asks, on the Runs page.
```

This calls `playbook.run`, and the run shows on **Runs** like any other. A playbook with no Plays stops with `error: Port Testing has no Plays to run. Add one first.`, and a Play it doesn't have, given with `--play` or `--automatic-play`, with `error: Port Testing has no Play called Scan.` [Runs](runs.md) shows how to follow a run, give your OK, send the model a new instruction, and stop it.

Every playbook can run automatically, the ones Carpathian sends you included, since you choose it when you run. Carpathian's access levels still decide which of its playbooks you may run at all.

A model Play works with its playbook's tools only. The model reads the playbook's instructions first, then the Play's, then the input.

If you made workflows in an earlier Synevyr, each one is now a playbook with a Play for each step, and its past runs show under that playbook's name. It takes the instructions, tools and skills of the playbook its first step used. A workflow whose steps used no playbook becomes one with no instructions and no tools, so open it, write its instructions, turn on the tools it needs, and save.

A Play that ran another playbook, from before workflows came back, is now a model Play with the same name and place. Its instructions tell the model to do what that playbook does, and list that playbook's Plays' instructions in order. It works with the tools of the playbook it's in, so to use the other playbook's tools, put both playbooks in a [workflow](workflows.md) and remove the Play.

## 9. Edit or rename a playbook

In the app, choose **Edit** on the playbook's card, change what you like, and choose **Save**. A playbook Carpathian sent you shows a **From Carpathian** pill in place of **Edit**, since Carpathian keeps it up to date. Saving over it or removing it from a terminal stops with "Firewall review comes from Carpathian, so it can't be changed or removed.", with its own name. To rename it, change **Name**. A chat that has the playbook chosen follows the new name, so **Playbook** in Chat shows it the next time you look.

The editor keeps what the playbook saved, even what Synevyr can't offer right now. A model that isn't connected right now stays chosen in **Model** under its own name, so saving keeps it. A tool Synevyr no longer has, such as one from an integration you removed, stays under **Tools** with a **Missing** pill and the hint "Synevyr has no tool by this name now. Turn it off to take it off this playbook." Turn it off and it stays in the list, off and still marked Missing, so you can turn it back on before you save, such as when its integration is only down for a while. **Save** takes it off the playbook.

If the playbook was renamed or deleted somewhere else, such as from a terminal, after Playbooks listed it, choosing **Edit** opens a page that says "This playbook couldn't be found. It may have been renamed or deleted." Choose **Back** to return to Playbooks, which lists it as it is now.

From a terminal, save it again with `--replaces` and the name it's saved under. Give every field each time, skills and tools included, since the save replaces the whole playbook:

```console
$ synevyr playbook save --replaces Analyst --name "Numbers analyst" --description "Works through numbers step by step." --category Data --instructions "You're an analyst. Show your working, then give the answer on a line of its own." --tool math.calculate --tool time.now
Saved Numbers analyst.
```

When the name changes, the save renames the playbook, and every Play that runs it follows the new name. So does a run waiting for your OK: when it goes on, its step takes on the renamed playbook. Edit a starter the same way: open it in the app, or give `--replaces Writer --name Writer`.

## 10. Copy a playbook between the Playbook Library and a workspace

The Playbook Library holds the playbooks you reuse in every project. Each workspace holds its own copies, which you can change for that project alone. Say you test a client's network this month: copy Port Testing into that client's workspace and tune it there, and the Library keeps the original for the next client.

1. Select **Playbook Library** in the sidebar. Each playbook's card has **Add to This Workspace**. Choose it, type a name under **Name in this workspace**, such as `Port Testing`, and confirm. The copy shows under **Playbooks** in **This Workspace**. The library card then reads `In this workspace as Port Testing.`, and its **Add to This Workspace** goes away, since the playbook is already here.
2. When the Library playbook changes later, the copy's card says `Port Testing in the Playbook Library changed since you added it.` Choose **Update** to take the change. The copy keeps its name and stays in its workspace, and your own changes to it are replaced.
3. To go the other way, open **Playbooks** in **This Workspace**, choose **Add to Playbook Library** on a playbook you'd like in every project, and type its name under **Name in the Playbook Library**. Once it's in the library, the button goes away from that playbook.

From a terminal, copy with `synevyr playbook copy`, naming the copy with `--as` and the workspace by its id from `synevyr workspace list`. Leave out `--workspace` to copy into the Playbook Library instead:

```console
$ synevyr playbook copy "Port Testing" --as "Port Testing" --workspace 1
Copied Port Testing to Port Testing in workspace 1.
$ synevyr playbook update "Port Testing"
Updated Port Testing from Port Testing in the Playbook Library.
```

A name another playbook in the same place holds stops with `PLAYBOOK_EXISTS`, so pick another name.

## 11. Ask a model to suggest changes

A suggestion is a change to a playbook's description, instructions, skills or the instructions of its Plays that a model proposes, with its reason, and that waits for you. Say the Researcher keeps citing pages without their dates: ask for suggestions from a run where that happened, and the model may suggest a line in its instructions about dating sources.

To have every run do this on its own, add a Review Play, usually as the last Play:

1. Under **Plays**, choose **Add a Review**. Its **Name** reads `Review the Run`.
2. Under **Kind of Review**, pick what the model looks for in the run's log. **Review the Run** looks at the whole run. **Learn From Failures** looks at failed steps and tool calls that failed or were turned down. **Cut Wasted Work** looks for repeated or needless calls. **Check the Result** compares the output with the task. **Sharpen the Plays** rewrites any Play's instructions the model misread. Picking one names the Play after it and fills in **What to Look At**.
3. To write your own, pick **My Own** and say what the model should check in **What to Look At**, such as `Did every source have a date?`.
4. Choose **Save**. Add more than one review if you'd like, each with its own kind. From a terminal, the same Play is `--play "review:Review the Run:Did every source have a date?"`, and `synevyr playbook show` lists it as `Review the Run (reviews the run)`.

When a run gets to it, the model reads the run so far, its input and each step's output, errors, goal checks and tool calls with their results, and saves one suggestion for this playbook. It can rewrite the playbook's instructions or the instructions of any of its Plays, so each run you keep a suggestion from makes the next one better. It can't add, remove or reorder Plays. The step's output is the model's reason, and what came into the step passes on to the next Play unchanged. The suggestion waits on the **Suggestions** tab like any other, so nothing about the playbook changes until you keep it. If the model's reply isn't a suggestion the playbook can take, the run fails at that step with the reason.

1. Open a saved playbook from **Playbooks** and select the **Suggestions** tab beside **Settings**. A playbook you haven't saved yet has no tabs.
2. Under **Run to learn from (optional)**, leave **No run, the playbook alone**, or pick a finished run of this playbook, such as **Run 7 of Researcher**. The model reads that run's steps, its goal checks and what it wrote, as well as the playbook.
3. Select **Ask for Suggestions**. That calls `playbook.suggest`. While the model reads, **Cancel** takes its place, and stops the request. If the reply isn't one the playbook can take, such as one that names a tool, a grade or a skill you haven't saved, **Couldn't get suggestions.** shows with the reason and nothing is stored.
4. Each suggestion shows as a card, such as **Suggestion 3**, read from `suggestion.list`. **Why** gives the model's reason, and each part it would change shows **Now** beside **Suggested**, so you read both before you choose. A Play's new instructions show under its name, such as **Play: Draft**. The model can't suggest tools, pre-authorizations or a model, so a suggestion never widens what the playbook may do.
5. Select **Keep** to apply it through `suggestion.keep`. The **Settings** tab shows the kept text, and the suggestion leaves the list. If you saved the playbook after the suggestion was made, keeping it could undo your change, so it's refused with **The playbook changed since this suggestion was made, so keeping it could undo that change. Discard it and ask for a new suggestion.**
6. Select **Discard** to drop it through `suggestion.discard`. The playbook doesn't change. With none left, the tab reads **No suggestions yet**.

## 12. Remove a playbook

Remove a playbook you no longer need. Its [memories](memories.md) go with it. The skills it included stay saved.

In the app, open the playbook, choose **Delete** at the bottom of its page, then **Delete Playbook**. **Cancel** takes the place where **Delete** was, so a second click there cancels instead of deleting, while a double click on **Delete** leaves both open. A double click on **Delete Playbook** deletes it once: the second click does nothing, whether it lands while the delete goes through or on Playbooks once that page has opened. You're back on Playbooks, and its card is gone.

From a terminal:

```console
$ synevyr playbook remove "Numbers analyst"
Removed Numbers analyst.
```

This calls `playbook.remove`. A starter you remove stays removed, even after Synevyr restarts.

A playbook a workflow uses can't be removed, so no workflow loses a box by surprise. In the app, **Name** turns red, and the reason under it names the workflows that use it. From a terminal:

```console
$ synevyr playbook remove "Port Testing"
error: Port Testing is in the workflow Nightly Check. Take it out there, then remove it.
Take it out of each workflow with `synevyr workflow save --replaces`, or on the Workflows page.
```

## From your own client

Playbooks came in protocol 1.5, and `category`, `plays` and `playbook.run` in 1.6. Protocol 2.0 removed the `workflow.*` methods, and 2.5 brought them back for workflows that live in a workspace, as [Workflows](workflows.md) shows. Protocol 2.5 also added `automatic` on each Play and on `playbook.run`, and dropped the `playbook` kind of Play. These are the methods, and the param each one adds:

| Method | Params | Answers with |
| --- | --- | --- |
| `playbook.list` | none | `playbooks`: each with `name`, `description`, `category`, `instructions`, `skills`, `tools`, `preauthorized`, `model`, `plays` and `updated_at` |
| `playbook.save` | `name`, `description`, `category`, `instructions`, `skills`, `tools`, `preauthorized`, `model` and `plays`, plus `replaces` to edit a saved one | the playbook as saved, with each skill and tool once, each tool by the name clients use |
| `playbook.run` | `playbook`, `input`, and optionally `play`, `automatic`, `max_turns` and `workspace` | the run, with the playbook's name in `playbook`, and `play` when one Play runs |
| `playbook.remove` | `name` | `null` |
| `playbook.copy` | `name`, `copy` for the copy's name, and optionally `workspace`, left out for the Playbook Library | the copy, with `workspace`, `copied_from` and `behind` |
| `playbook.update` | `name`, a workspace copy | the copy with the Library playbook's content |
| `session.complete` | `playbook`, next to `messages` and `model` | the answer, as before |

Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1400 | `PLAYBOOK_NOT_FOUND` | No playbook has the name, at `/name` or `/playbook` |
| 1401 | `PLAYBOOK_EXISTS` | `playbook.save` gives a name another playbook holds, at `/name` |
| 1402 | `PLAYBOOK_IN_USE` | `playbook.remove` names one a workflow's box runs, at `/name`. The message names those workflows |
| 1403 | `PLAYBOOK_NEEDS_TOOLS` | The chat's model can't call tools and its playbook offers some, at `/model` |
| 1300 | `TOOL_NOT_FOUND` | `playbook.save` names a tool no one can call, at its place, such as `/tools/2` |
| 1600 | `SKILL_NOT_FOUND` | `playbook.save` names a skill no one saved, at its place, such as `/skills/1` |

`category` came in protocol 1.6 and is optional on the wire. A client that sends none saves the playbook with an empty one, which means uncategorized, so a client that edits a playbook sends back the category it read. `playbook.list` answers with the playbooks by name, and a client groups them by category itself.

`playbook.save` refuses anything else wrong with `INVALID_PARAMS` at the field, such as `/instructions` when they're blank, `/category` when it has a line break or tab, `/skills/1` when that skill's name is blank, `/tools/2` when that tool's name is blank, or `/preauthorized/0` for a tool it doesn't offer. For Plays it points at `/plays/1/name` when two Plays share a name, and `/plays/0/instructions` when a model Play has none. A Play's `kind` is `model` or `approval`, and its `automatic` is left off the wire when false. `playbook.run` refuses a Play the playbook doesn't have at `/play` or at its place in `automatic`, such as `/automatic/0`, and a playbook with no Plays at `/playbook`, before any run starts. A run's step that went automatically carries `"automatic": true`, and a call it ran carries the grant `{"kind": "automatic"}`.

## What to try next

- Save a playbook for a job you do every week, offering only the tools it needs.
- Put the steps of that job in it as Plays, with a Wait for my OK before anything that changes a system.
- Run one playbook after another, with [Workflows](workflows.md).
- Write down how your team does that job as a skill, with [Skills](skills.md), and include it.
- Let the playbook carry facts into later answers, with [Memories](memories.md).
- Follow a run, give your OK, steer it or stop it, with [Runs](runs.md).
- Read how grades and approvals decide which calls wait, in [Tools models call](tools.md).

## Keywords

self-improvement, Kind of Review, Learn From Failures, Cut Wasted Work, Check the Result, Sharpen the Plays, My Own, Play instructions suggestion, tutorial, playbooks, playbook, role, roles, Synevyr app, Playbooks page, Library, New Playbook, playbook editor, Playbook picker, Chat, Who does it, Delete Playbook, double click on Delete Playbook, double click on Delete, starters, starter categories, category, categories, --category, uncategorized, Research, Writing, Data, Defense, From Carpathian, Carpathian playbooks, read only, Security Testing, category chips, chips filter, authorized security testing, written permission to test, scope, Writer, Researcher, Fact checker, Comparison analyst, Summarizer, Technical writer, Data analyst, Query writer, Spreadsheet helper, Detection engineer, Incident responder, Surface mapper, Scan planner, Network assessor, Vulnerability researcher, Web app tester, Header reviewer, Scanner triage, API tester, API spec reviewer, Cloud config reviewer, Server hardening reviewer, Infrastructure code reviewer, Report writer, Executive summary writer, Remediation planner, defensive security, instructions, system message, skills, skill switches, skill order, Move up, Move down, missing skill, Plain language, Source checking, Phishing triage, --skill, memories, tools a playbook offers, pre-authorize, pre-authorized, preauthorized, pre-authorization limit, 16 calls, kept pre-authorization, blank tool name, default model, no tools, G2, G3, approvals, synevyr playbook list, synevyr playbook show, synevyr playbook save, synevyr playbook remove, synevyr ask --playbook, --tool, --preauthorize, --replaces, rename a playbook, rename follows in Chat, Missing tool, model not connected, couldn't be found, edit a starter, playbook.list, playbook.save, playbook.remove, session.complete, protocol 2.0, protocol 2.5, migrated workflows, workflows, PLAYBOOK_NOT_FOUND, PLAYBOOK_EXISTS, PLAYBOOK_IN_USE, PLAYBOOK_NEEDS_TOOLS, TOOL_NOT_FOUND, Cancel in place, protocol 1.5, protocol 1.6, --category none, categories in the app, Category field, No Category, categories in use, grouped by category, ran without asking, pre-authorized by the playbook, suggestions, Suggestions tab, Ask for Suggestions, Run to learn from, Keep, Discard, Now and Suggested, playbook changed since, No suggestions yet, playbook.suggest, suggestion.list, suggestion.keep, suggestion.discard, category filter, filter by category, Plays, Play, book on one topic, starter Plays, Plays filled in, Assumptions, Check the Plan, Source citing, Port Testing, Add a Play, Add a Wait for My OK, Add a Review, Review Play, Review the Run, What to Look At, review:NAME, reviews the run, Remove Play, New Run, run map, Runs on Its Own, Always Runs on Its Own, Every Play, run one Play, --play, synevyr playbook run, playbook.run, plays, Start Run, Run Automatically, runs automatically, automatic, automatic Plays, --automatic, --automatic-play, Run Without Stopping, Saved to run automatically, unattended run, run without asking, G3 automatic, Play that ran a playbook, playbook kind removed, Add to This Workspace, Add to Playbook Library, Playbook Library copy, Update, changed since you added it, synevyr playbook copy, synevyr playbook update, --as, playbook.copy, playbook.update
