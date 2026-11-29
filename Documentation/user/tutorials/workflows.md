---
covers:
  - workflow.save
  - workflow.list
  - workflow.remove
  - workflow.run
  - run.list
  - run.get
  - run.watch
  - run.changed
  - run.approve
  - run.cancel
---

# Workflows

A workflow is a chain of steps you save once and run whenever you need it. One model drafts, the next model checks, and you approve before anything goes out. Synevyr runs it, keeps every step's output, and shows you where each run stands.

Any agent connected to Synevyr can run your workflows too. The app is one controller; the `synevyr` command and your own agents are others, and every run records which one started it.

You need the Synevyr app open with at least one provider connected. [The Synevyr app](desktop-app.md) walks through that.

## 1. Make a workflow

Open **Workflows** and select **New Workflow**. Give it a name, such as `Contract review`, and a line on what it's for.

Each step is either a **Model** step or an **Approval**:

- A model step sends its input to a model. The **Instruction** goes first, as the model's instructions, then the input. Pick a model, or leave **The only model connected** when you have just one.
- An approval stops the run until you look at what the steps above produced and approve or reject it.

Steps run top to bottom, and each one works on what the step above produced. Use the arrows to reorder them. For example:

1. **Extract terms** (Model): "Pull out every date, amount and party."
2. **Flag risks** (Model): "List anything unusual in these terms, most serious first."
3. **Approve** (Approval).
4. **Summarize** (Model): "Write a three-line summary for the team."

Select **Save**. That calls `workflow.save`, which checks the workflow and stores it. The Workflows list comes from `workflow.list` and shows each workflow's last run.

## 2. Run it

Select **Run** on the workflow, paste what the first step should work on, and select **Start Run**. That calls `workflow.run`, which starts the run in the background and answers at once with its number, so the app opens the run straight away.

The run page fills in as it goes. It uses `run.watch`, which sends a `run.changed` update every time a step starts, writes, or finishes. You'll see each step's status, which model answered, how long it took, and its output as the model writes it. The bar at the top counts steps done.

Closing the window doesn't stop the run when Synevyr runs on its own. Open **Runs** to find it again; that list comes from `run.list`, and each run page from `run.get`.

## 3. Approve or reject

When a run reaches an approval step, it waits. The **Approvals** count in the sidebar goes up, and **Home** lists it under **Needs you**.

Open it from either place. You'll see exactly what the steps above produced. Select **Approve** to send it on to the next step, or **Reject** to end the run as failed. Both call `run.approve`.

Only add approvals where they matter, such as before anything leaves your machine. A run that stops for every small step teaches you to approve without reading.

## 4. Stop a run

Select **Stop Run** on a run that's working or waiting. That calls `run.cancel`, which stops the step in progress and hangs up on the provider, so the model stops writing too. The steps it never reached are marked **Skipped**.

## 5. Delete a workflow

Open the workflow and select **Delete**, then **Delete Workflow**. That calls `workflow.remove`. Its past runs stay in **Runs**.

## What's next

**Agents** lists every controller that has started a run, from this app to your own agents. An agent connects to the same local socket, starts runs with `workflow.run`, and follows them with `run.watch`, so it never has to poll.

## Keywords

workflows, workflow, steps, model step, approval, approve, reject, run, runs, run history, stop a run, cancel, controller, agents, human in the loop, workflow.save, workflow.run, run.watch, run.approve
