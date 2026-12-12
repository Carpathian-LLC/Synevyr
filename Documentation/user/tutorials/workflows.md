---
covers:
  - synevyr workflow list
  - synevyr workflow show
  - synevyr workflow save
  - synevyr workflow run
  - synevyr workflow remove
  - workflow.list
  - workflow.get
  - workflow.save
  - workflow.run
  - workflow.remove
---

# Workflows

A workflow runs one playbook after another. You put playbooks on a canvas as boxes, draw arrows from one box to the next, and give each arrow rules that decide when a run takes it. Say you test your lab machine with Port Testing, and want Report writer to write up what it found, but only when it found open ports. That's two boxes, one arrow between them, and an Answer Mentions rule on the arrow that looks for `open port`.

Each workflow lives in one workspace. Its runs work in that workspace's folder, so a file one playbook saves there is a file the next one can read. A [playbook](playbooks.md) holds the steps of one job as Plays, and a workflow is how you join several of those jobs.

By the end of this tutorial you'll have built a workflow on the canvas, given its arrows rules, run it, run it without stopping, and removed it.

You need:

- Synevyr running, with at least one provider connected. [Your first answer through Synevyr](first-answer.md) walks through both.
- A workspace. The examples use workspace 1, and [Workspaces](workspaces.md) shows how to make one.
- Two playbooks with Plays. The examples use Port Testing, which step 6 of [Playbooks](playbooks.md) makes, and the Report writer starter. Test only machines you own or have written permission to test.

Each step shows the Synevyr app first, then the same thing with the `synevyr` command.

## 1. See the workflows

In the app, choose **Workflows** under This Workspace in the sidebar. It lists the workflows of the workspace chosen at the top of the sidebar. With none saved, it reads **No workflows yet**. Each saved one is a card with its name, what it's for, how many playbooks it runs, such as **2 playbooks**, and **Edit**.

From a terminal, name the workspace:

```console
$ synevyr workflow list --workspace 1
No workflows in this workspace yet. Save one with `synevyr workflow save`, or on the Workflows page.
```

This calls `workflow.list`. Once you've saved one, it lists each workflow with how many boxes and arrows it has:

```console
$ synevyr workflow list --workspace 1
NAME           BOXES  ARROWS  DESCRIPTION
Nightly Check  3      2       Tests the lab machine, then writes it up.
```

## 2. Put playbooks on the canvas

Start a workflow and put the playbooks it runs on the canvas.

In the app, choose **New Workflow**. Type `Nightly Check` in **Name** and `Tests the lab machine, then writes it up.` in **What it's for (optional)**. Then:

1. The **Playbooks** card beside the canvas lists every playbook in this workspace. A playbook in the Playbook Library shows here once you add it to the workspace. Drag **Port Testing** onto the canvas, and its box shows where you drop it, with its name and how many Plays it holds, such as **3 Plays**. A long name is cut short on the box. Press a playbook in the list without dragging and its box goes in the next free spot.
2. Drag **Report writer** onto the canvas the same way.
3. Choose **Add a Wait for My OK** above the canvas. Its box stops the run until you give your OK.
4. Drag a box to move it. It lines up with the dots on the canvas as you let go. With the keyboard, press Tab until a box is picked, then use the arrow keys.

To look around a big workflow, scroll the canvas, or drag an empty part of it. Choose **Zoom In** or **Zoom Out** above the canvas, or hold Command (Ctrl on Windows and Linux) and scroll, or pinch on a trackpad. The number between the zoom buttons shows how close you are, such as **100%**. **Fit to View** zooms out until every box shows. **Tidy Up** lines the boxes up in columns, each box one column to the right of the box its arrow comes from. Click an empty part of the canvas to unpick a box or an arrow.

## 3. Join boxes with arrows

An arrow says where the run goes after a box. Each box has a dot on its right edge, where its arrows leave, and a smaller dot on its left edge, where arrows come in.

1. Drag from Port Testing's dot to the Report writer box. A curved arrow joins them, from the dot to Report writer's left edge, labeled **Always**, since it has no rules yet and a run takes it every time.
2. Drag from Port Testing's dot to the Wait for My OK box, so the scan has a second way to go.
3. With the keyboard, press Enter on a dot, then Tab to the box it should lead to and press Enter. Press Esc to stop without joining.

A box can't point at itself, and two boxes have at most one arrow each way. A run starts at every box no arrow points to. When several arrows from a box are taken, the boxes they lead to run side by side.

To take something out, pick a box or an arrow and choose **Remove**, or press Delete or Backspace on it. A box goes with its arrows.

## 4. Add rules to an arrow

Rules decide whether a run takes an arrow, and every rule on an arrow has to match. The **Rules** card beside the canvas holds one of each:

| Rule | The run takes the arrow when |
| --- | --- |
| Always | Every time |
| The Model Decides | A model reads the box's answer and finds it fits what you wrote in **What This Path Is For**, such as `The scan found open ports` |
| You Decide | You say yes. The run stops and asks you on **Approvals** |
| Answer Mentions | The box's answer has the words you type in **Words**, in any case |
| File Exists | The workspace has the file you name in **File Name**, such as `report.md` |
| Otherwise | No other arrow from the same box is taken |

1. Click the arrow from Port Testing to Report writer. A card called **Port Testing to Report writer** opens under the canvas, reading **No rules yet, so a run always takes it.**
2. Drag **Answer Mentions** from the **Rules** card onto that arrow. You can also press a rule while an arrow is picked. Type `open port` in **Words**. The arrow's label reads **Mentions open port**.
3. Click the arrow to the Wait for My OK box and drag **Otherwise** onto it. Now a scan that finds no open ports waits for you to look.
4. **Remove Rule** takes one rule off. **Remove Arrow** takes the arrow out and keeps both boxes.
5. Choose **Save**. Where you put each box saves with the workflow.

Synevyr checks a workflow before it saves it, and a refused save changes nothing. The field it's about turns red with the reason under it, and the app opens the arrow it's on. A The Model Decides with nothing in **What This Path Is For** reads `Say what this path is for.`, an Answer Mentions with no words reads `Type the words to look for.`, and a File Exists with no name reads `Type the file's name.`

## 5. Save a workflow from a terminal

`synevyr workflow save` reads a workflow as JSON from standard input. Each box has an `id`, a `kind` of `playbook` with the playbook's name or `wait`, and its place on the canvas in `x` and `y`. Each arrow names the box it leaves in `from` and the box it goes to in `to`, with its `rules`:

```console
$ cat nightly.json
{
  "name": "Nightly Check",
  "description": "Tests the lab machine, then writes it up.",
  "boxes": [
    { "id": 0, "kind": "playbook", "playbook": "Port Testing", "x": 24, "y": 24 },
    { "id": 1, "kind": "playbook", "playbook": "Report writer", "x": 280, "y": 24 },
    { "id": 2, "kind": "wait", "x": 280, "y": 136 }
  ],
  "arrows": [
    { "from": 0, "to": 1, "rules": [{ "kind": "answer_mentions", "words": "open port" }] },
    { "from": 0, "to": 2, "rules": [{ "kind": "otherwise" }] }
  ]
}
$ synevyr workflow save --workspace 1 < nightly.json
Saved Nightly Check.
```

This calls `workflow.save`. The other rules are `{ "kind": "always" }`, `{ "kind": "model_decides", "purpose": "..." }`, `{ "kind": "you_decide" }` and `{ "kind": "file_exists", "file": "..." }`.

`synevyr workflow show "Nightly Check" --workspace 1` prints a saved workflow in the same form, through `workflow.get`. To edit one, save what it prints to a file, change the file, and save it back with `--replaces` and the name it's saved under:

```console
$ synevyr workflow show "Nightly Check" --workspace 1 > nightly.json
$ synevyr workflow save --workspace 1 --replaces "Nightly Check" < nightly.json
Saved Nightly Check.
```

The save stops with `error:` and the reason when:

- Another workflow in the workspace has the name: `error: This workspace already has a workflow called Nightly Check.`
- A box runs a playbook no one saved: `error: No playbook is called Fuzzing. Pick one from the playbook list.`
- Two boxes share an id: `error: Two boxes have the id 1. Give each its own.`
- An arrow names a box that isn't there: `error: No box has the id 7.`
- A rule is missing what it checks for, with the same reasons as in the app.
- The workflow has more than 100 boxes.

## 6. Run it

Run the workflow, and follow it box by box.

In the app, choose **Run** on Nightly Check's card on the Workflows page, or open it and choose **Run Workflow**. A card opens with a map of the workflow's boxes. Type what the first box works on in **Input**, such as `the lab machine at 10.0.0.5`, and choose **Start Run**. The run's page opens.

The run's page shows the workflow as you drew it, and each box lights up as the run reaches it. Select a box to read its steps beside the map. A playbook's box runs the playbook as a run of its own, and **Open Run** on its step opens that run. When it finishes, its last answer goes to the box each taken arrow leads to. Each box's run is told the workflow's name and the input you started the workflow with, along with the answer it was handed. Here Port Testing runs, and if its answer mentions `open port`, Report writer writes it up. If it doesn't, the Otherwise arrow is taken and the run waits for your OK.

An arrow with You Decide stops the run and asks, such as **Go to Report writer?**, on **Approvals**. **Approve** takes the arrow and **Reject** leaves it, and the run goes on with any other arrows that were taken. A Wait for My OK box is different: rejecting it ends the run.

The run ends when no arrow is left to follow. It ends as failed when a box's run fails, or when a model can't be asked about a The Model Decides rule. Arrows may loop back to an earlier box, and a run visits at most 100 boxes, so a loop always ends.

From a terminal:

```console
$ synevyr workflow run "Nightly Check" --workspace 1 the lab machine at 10.0.0.5
Started run 5 of Nightly Check. Follow it, and give your OK when it asks, on the Runs page.
```

This calls `workflow.run`. A workflow with no boxes stops with `error: Nightly Check has no boxes to run. Add a playbook to it first.`, and a name the workspace doesn't have with `error: No workflow in this workspace is called` and the name. [Runs](runs.md) shows how to follow a run, steer it and stop it.

## 7. Run it without stopping

Let the whole workflow go on its own, such as a test of your own infrastructure you want to run overnight.

In the app, turn on **Run Without Stopping** before you choose **Start Run**. Its hint reads `Every box runs on its own. You Decide takes the first arrow that matches.` Every Play of every playbook runs automatically, so its tool calls run without asking at every grade and its Wait for my OK passes. Every Wait for My OK box passes on its own. Of a box's arrows with You Decide whose other rules match, the run takes the first one you drew.

From a terminal, add `--automatic`:

```console
$ synevyr workflow run "Nightly Check" --workspace 1 --automatic the lab machine at 10.0.0.5
Started run 6 of Nightly Check. Follow it, and give your OK when it asks, on the Runs page.
```

Without it, a Play saved to run automatically still does, as [Playbooks](playbooks.md) step 7 shows. **Stop Run** stops a workflow's run at any point, and the playbook run going inside it stops too.

## 8. Remove a workflow

In the app, open the workflow, choose **Delete** at the bottom of its page, then **Delete Workflow**. Its runs stay on the Runs page.

From a terminal:

```console
$ synevyr workflow remove "Nightly Check" --workspace 1
Removed Nightly Check.
```

This calls `workflow.remove`.

A playbook a workflow uses can't be removed until you take its box out, and renaming a playbook renames it in every box that runs it.

## Where workflows fall short

- An Answer Mentions rule only looks for the words. An answer that says "no open ports found" mentions `open port` too, so pick words that only show up in the answer you mean, or use The Model Decides.
- The Model Decides is one model's reading of the answer. Treat its choice like any model's answer and read the run before you rely on it.
- A workflow lives in one workspace. To run the same chain in another, save it there too.

## From your own client

Workflows came back in protocol 2.5, each kept in one workspace. Every method names the workspace by its id in `workspace`:

| Method | Params | Answers with |
| --- | --- | --- |
| `workflow.list` | `workspace` | `workflows`: each with `workspace`, `name`, `description`, `boxes`, `arrows` and `updated_at` |
| `workflow.get` | `workspace`, `name` | the workflow |
| `workflow.save` | `workspace`, `name`, `description`, `boxes` and `arrows`, plus `replaces` to edit a saved one | the workflow as saved |
| `workflow.run` | `workspace`, `workflow`, `input`, and optionally `automatic` and `max_turns` | the run, with the workflow's name in `workflow` |
| `workflow.remove` | `workspace`, `name` | `null` |

Each refusal names the param it's about in its `data.field`:

| Code | Name | When |
| --- | --- | --- |
| 1200 | `WORKFLOW_NOT_FOUND` | No workflow in the workspace has the name, at `/name`, `/workflow` or `/replaces` |
| 1203 | `WORKFLOW_EXISTS` | `workflow.save` gives a name another workflow in the workspace holds, at `/name` |
| 1400 | `PLAYBOOK_NOT_FOUND` | A box runs a playbook no one saved, at `/boxes/N/playbook` |
| 1801 | `WORKSPACE_NOT_FOUND` | No workspace has the id, at `/workspace` |

`workflow.save` refuses anything else wrong with `INVALID_PARAMS` at the field, such as `/boxes/1/id` for an id two boxes share, `/arrows/0/to` for a box that isn't there, or `/arrows/0/rules/1/words` for an Answer Mentions with none. `workflow.run` refuses a workflow with no boxes at `/workflow`. A run of a workflow carries an empty `playbook`, and each of its steps that ran a playbook carries that playbook's run in `run`.

## What to try next

- Put a Wait for My OK box before any playbook that changes a system, so you see what came before.
- Give a playbook's Plays their own approvals and automatic switches, with [Playbooks](playbooks.md).
- Follow a run, give your OK, steer it or stop it, with [Runs](runs.md).

## Keywords

tutorial, workflows, workflow, Workflows page, This Workspace, New Workflow, Run, Run Workflow, run map, box lights up, Delete Workflow, canvas, boxes, box, arrows, arrow, join boxes, connect boxes, drag a playbook, Playbooks card, Rules card, rules tray, arrow rules, drag a rule onto an arrow, Always, The Model Decides, What This Path Is For, You Decide, Go to, Answer Mentions, Words, File Exists, File Name, Otherwise, Remove Rule, Remove Arrow, Remove, Add a Wait for My OK, Wait for My OK, box places, branching, side by side, loops, 100 boxes, MAX_BOXES, Run Without Stopping, automatic, --automatic, Open Run, workflow's run, synevyr workflow list, synevyr workflow show, synevyr workflow save, synevyr workflow run, synevyr workflow remove, --replaces, --workspace, workflow JSON, workflow.list, workflow.get, workflow.save, workflow.run, workflow.remove, WORKFLOW_NOT_FOUND, WORKFLOW_EXISTS, PLAYBOOK_NOT_FOUND, protocol 2.5, workspace workflows
