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
  - run.steer
  - hook.list
  - hook.save
  - hook.remove
  - hook.watch
  - hook.notified
---

# Workflows

A workflow is a chain of steps you save once and run whenever you need it. One model drafts, the next model checks, and you approve before anything goes out. Synevyr runs it, keeps every step's output, and shows you where each run stands.

Any agent connected to Synevyr can run your workflows too. The app is one controller and your own agents are others, and every run records which one started it. The `synevyr` command doesn't start runs.

You need the Synevyr app open with at least one provider connected. [The Synevyr app](desktop-app.md) walks through that.

## 1. Make a workflow

Open **Workflows** and select **New Workflow**. Give it a name, such as `Contract review`, and a line on what it's for.

A new workflow starts with one model step. **Add a Model Step** and **Add an Approval**, under the steps, add one at the end:

- A model step sends its input to a model. Its **Goal** says what the step should achieve, such as "Pull out every date, amount and party." The model gets the goal first, as its instructions, then the input. Pick a model, or leave **The only model connected** when you have just one.
- **Who does it** gives a model step a playbook, a role such as Writer or Researcher with its own instructions and tools. The model reads the playbook's instructions first, then the step's goal, and it's offered only the playbook's tools. It starts at No playbook. When the playbook sets a model, **Model** offers it first, as `The playbook's model` and its name, and a model you pick wins over it. A step's saved model that isn't connected right now stays chosen under its own name, so saving the workflow keeps it. [Playbooks](playbooks.md) shows how to make your own.
- An approval is a checkpoint: a slim card with a dashed border that reads "The run waits here for your approval. Rejecting ends the run." The run stops there until you look at what the steps above produced and approve or reject it. It has no model, goal or playbook, since you do that step yourself. An approval you add starts named Approve. Change its **Name** to say what you're checking, such as Check the summary, and **Approvals** and the run's page show that name while the run waits there. A blank name stops the save, with the reason in red under **Name**. A step stays the kind you added, so to turn a model step into an approval, remove it and add an approval in its place.

Steps run top to bottom, and each one works on what the step above produced. Use the arrows, **Move up** and **Move down**, to reorder them. Keyboard focus stays on the arrow you pressed as its step moves, so pressing Enter again moves the step one more place. A double click on an arrow moves the step one place, since the step moves out from under the pointer before the second click. Once the step reaches the top or the bottom, focus moves to the other arrow. To take a step out, select **Remove step**, the bin beside the arrows. A double click takes out that one step, never the one that moves up into its place. From the keyboard, focus then moves to **Remove step** on the step after it, or on the step above when you took out the last, and to the page's heading when no step is left. For example:

1. **Extract terms** (Model): "Pull out every date, amount and party."
2. **Flag risks** (Model): "List anything unusual in these terms, most serious first."
3. **Approve** (Approval).
4. **Summarize** (Model): "Write a three-line summary for the team."

Select **Save**. That calls `workflow.save`, which checks the workflow and stores it. The Workflows list comes from `workflow.list` and shows each workflow's last run.

If something's wrong, nothing is saved. The field with the problem turns red with the reason under it, such as **The workflow needs a name.** under **Name**, or **No playbook is called Writer. Pick one from the playbook list.** under a step's **Who does it** when that playbook was removed while you edited, and the cursor goes to it. Fix it and the red goes away as you type. A problem with no single field to point at, such as a workflow with no steps, shows at the top of the page instead.

What it's for is one line of text. Paste in a tab or a character that hides text on screen, such as one that flips the direction text reads in, and nothing is saved: **The description has a line break, tab or other hidden character. Use one line of text.** shows under **What it's for (optional)**. Playbooks and skills check theirs the same way.

Every workflow needs a name of its own, so saving never replaces another workflow. Give a new workflow a name another one already has and nothing is saved: **A workflow called Contract review is already saved. Choose another name.** shows under **Name**. Renaming a workflow follows the same rule. The workflow moves to its new name with all its steps, unless another workflow has that name, and then nothing changes and both stay as they were. Runs from before a rename stay in **Runs** under the old name. A workflow saved before Synevyr checked names as it does now, under a name holding a hidden character, opens and renames the same way, so you can give it a clean name.

If a workflow was renamed or deleted somewhere else, such as by an agent, after Workflows listed it, opening it shows a page that says "This workflow couldn't be found. It may have been renamed or deleted." Select **Back** to return to Workflows, which lists it as it is now.

## 2. Run it

Select **Run** on the workflow, paste what the first step should work on, and select **Start Run**. That calls `workflow.run`, which starts the run in the background and answers at once with its number, so the app opens the run straight away.

Leave the input blank and nothing starts: **The run needs an input for the first step to work on.** shows in red under **Input**, and goes away as you type.

### Let each step keep working until its goal is met

By default each model step answers once: the model reads its goal and the input, writes, and the run moves on. To let a step keep going until the goal is met, set **Turns per step** before you select **Start Run**. A turn is one reply from the model, so a limit of 10 lets a step search, read, and write over up to ten replies. That sends `max_turns` with `workflow.run`. Leave it blank and each step answers once, as before.

With a turn limit, each model step is offered one more tool, `run_goal_met`. The model calls it with a short summary once it judges the goal met. A reply that calls no tool goes back to the model with a reminder to keep going. Each tool call still asks you first when its grade says so.

Before the step ends, a second model checks the claim. It gets no tools and none of the step's conversation, only the goal, the input, what the model wrote and its summary, and it answers met or not met with a reason. When it says met, the step ends. When it says not met and turns are left, its reason goes back to the model, which keeps working and can report again. When it says not met on the last turn, the step fails with **The model reported the goal met on its last turn, but a second model's check found it not met:** and the reason. When the check can't be made, because the request failed or the answer couldn't be read, the step ends on the model's own report and is never counted as met.

In place of that call's card, the step shows a box headed **The model reports the goal met** with the model's summary under it, hidden characters marked. Under it, **A second model's check** reads **Met**, **Not met** or **Couldn't check**, with its reason under the verdict, hidden characters marked. Met and not met are that second model's reading, not proof. Couldn't check says nothing checked the goal. Neither the report nor the check lets the run do more than it could before. Read the step's output before you rely on it.

If the model uses up its turns without reporting the goal met, the step fails with **The model didn't report the goal met in 10 turns, so the step stopped. Raise the turn limit, or split the goal into smaller steps.** and the run stops there. A model that can't call tools can't report a goal met either, so a run with a turn limit on one fails at that step and says to pick a model that can, or to run without a turn limit.

Enter anything but a whole number from 1 to 64 and nothing starts: **Enter a whole number from 1 to 64, or leave it blank.** shows in red under **Turns per step**, and goes away as you type. An agent that sends `max_turns` outside that range gets **A run takes 1 to 64 turns a step.** from Synevyr itself.

The run page fills in as it goes. It uses `run.watch`, which sends a `run.changed` update every time a step starts, writes, or finishes. You'll see each step's status, the playbook it works in, such as **Researcher playbook**, which model answered, or the one it'll ask while it hasn't started, how long it took, its output as the model writes it, and a card for each tool call the step made. A step waiting on a tool call keeps what the model wrote before the call in view under the card, so you can read what it set out to do before you decide. The bar at the top counts steps done.

A model can write characters that don't show on screen, such as one that flips the text after it to read right to left, so what you read isn't what the next step gets. The run page shows each one as a small marked code in the place it sits, such as `U+202E`, in a step's output and in the finished run's summary, and keeps the model's line breaks as it wrote them, Windows line endings included, which show as plain line breaks. The **Input** card marks them the same way in what the run started from, since a connected agent can start a run with text you never typed. A running step reads **Waiting for the model to write...** until there's output to show. A Windows line ending can arrive split across two pieces, so a carriage return at the very end waits for the next piece before it shows, and a step whose output so far is only that still reads **Waiting for the model to write...**.

Closing the window doesn't stop the run, because Synevyr keeps running in the menu bar or tray until you quit it. Open **Runs** to find it again; that list comes from `run.list`, and each run page from `run.get`.

## 3. Approve or reject

When a run reaches an approval step, it waits. The **Approvals** count in the sidebar goes up, and **Home** lists it under **Needs you**. A model step's tool call that asks you first, such as fetching a web page, waits there too, with **Approve** and **Decline** on its card, as [Tools models call](tools.md) shows.

Open it from either place. You'll see exactly what the steps above produced. Select **Approve** to send it on to the next step, or **Reject** to end the run as failed. Both call `run.approve`. The **Approvals** count goes down as soon as your decision goes through. On **Approvals**, keyboard focus then moves to the same button on the next run waiting, or on the one above when you decided the last, and to the page's **Approvals** heading when nothing is left. A double click on **Approve**, **Reject** or a call's **Decline** decides one run: the second click does nothing, so it can't decide the next run, which moves up into its place.

The run's own page reloads the run every two seconds while it waits, and again when you decide there. A reload never starts while another is still on its way, so a slow answer can't land after a newer one and take the page back a step. When a live update arrives while a reload is on its way, the page keeps the update and drops that reload's answer, which may be older, and the next reload loads the run again. If the page loses touch with Synevyr, such as while Synevyr restarts, **Couldn't reload the run.** shows at the top with the reason, or **Couldn't load the run.** when the run hadn't shown yet. Every two seconds the page loads the run again and picks its live updates back up. The notice stays put, without blinking, until both go through, then goes away on its own, even when the run has moved on by then.

An approval waits as long as you need. Quit Synevyr while a run waits and it's still waiting when Synevyr opens again, still in the **Approvals** count, and approving it picks the run up at the next step. If Synevyr quits just as you select **Approve** or **Reject**, your choice may not go through. The run is then still waiting when Synevyr opens again, so decide again there. It stays in the list from `run.list` too, however many runs have started since. Quitting does end a run in the middle of a model step, because a half-written reply can't be picked back up. That run shows as failed with "Synevyr stopped while this run was going."

A model step waiting on a tool call is different: it keeps waiting when Synevyr quits, and when you approve the call it goes on where it stopped. It goes on with the model that began it and the tools it was offered then, even if you changed the step's playbook or model since, because only that model can pick up the work it started. If you removed that model's provider in the meantime, the run fails as Synevyr opens, before the call asks you anything, and says why, such as **Research: The step began on llama3.2 at ollama, and ollama is no longer connected, so it can't go on. Run the workflow again to start it on a connected model.** Run the workflow again and the step starts afresh on a model that's connected.

Only add approvals where they matter, such as before anything leaves your machine. A run that stops for every small step teaches you to approve without reading.

## 4. Approve once and let it run

A step that works over several turns may call the same tool many times, such as fetching one page after another. On a waiting call's card, select **Approve and Let It Run** instead of **Approve**. The button sits between **Approve** and **Decline** on the run's page and on **Approvals**, and the card's hint says what it does. That calls `run.approve` with `standing` set: the call runs, and the run's later calls of the same tool go ahead without asking, up to 16 of them. Each of those cards reads **Ran without asking, on your standing approval.** If Synevyr refuses, the card says why, such as **Couldn't approve web.fetch.** followed by the reason, and the call keeps waiting.

Some calls still ask:

- A tool at G3 asks every time unless you put it on Auto, and its card has no **Approve and Let It Run**. An integration's tools start at G3. Raise a tool to G3 while the run goes, and its calls ask again from the model's next turn.
- A call of another tool asks the first time, as any call would.
- After 16 calls of the tool, the next one asks again. Approve it the same way for 16 more.
- An approval step always asks.

A standing approval lasts only for this run. It's gone when the run ends, or when Synevyr quits while the run waits, so a run picked up after Synevyr opens again asks you again. To stop a tool from asking at all, lower its grade below G2 where its floor allows, as [Tools models call](tools.md) shows.

## 5. Send an instruction while it runs

You can tell a running step something new without stopping it, such as "Check the second file too." While a run is working or waiting on you, its page has a **Send an Instruction** card. Type in **Instruction** and select **Send**, or press Enter; Shift and Enter adds a new line. That calls `run.steer`. **Send** turns into **Take Back**, and **Waiting for the model to read it.** shows beside it until the model reads your instruction as its next turn starts. Then the box empties and the line reads **The model read your instruction.**

- While the run waits on you, your instruction waits too, and the model reads it once the run goes on.
- When the step has no turn limit and its model has already answered, the model takes one more turn to read your instruction.
- Select **Take Back** to withdraw it before the model reads it, and the line reads **Taken back before the model read it.** If the model read it first, it stays read.
- If the run ends before the model reads it, such as when you stop the run, the card goes away and **Couldn't send the instruction. Run 7 has finished, so its model can't read an instruction.** shows in its place. The model never sees it.
- A blank instruction isn't sent: **The instruction is blank. Say what the model should do next.** shows in red under **Instruction**, and goes away as you type.
- Leaving the run's page doesn't take an instruction back. It still goes to the model.

An instruction the model has read stays part of the step, so a run picked up after Synevyr opens again still has it. One the model hasn't read yet when Synevyr quits is lost, so send it again.

## 6. Stop a run

Select **Stop Run** on a run that's working or waiting. It's at the top of the run's own page, beside each run still going on **Runs**, and beside each run under **Running Now** and each run waiting under **Needs you** on **Home**. That calls `run.cancel`, which stops the step in progress wherever it is: it hangs up on the provider, so the model stops writing, and it stops a tool that's running, so the call's card reads **Stopped**. The steps it never reached are marked **Skipped**. When the run was waiting on you, the **Approvals** count goes down as soon as it stops. From the keyboard, focus then moves to **Stop Run** on the next run still going, or on the one above when you stopped the last, and to the page's heading when none is left.

If the stop doesn't go through, **Couldn't stop the run.** shows with the reason in a notice of its own, so a **Couldn't reload the run.** notice above it stays in view too. On **Runs** and **Home** the notice names the run, such as **Couldn't stop run 7.**, and each run that couldn't stop keeps a notice of its own, so a second failure never hides the first. Select **Stop Run** again to try once more. From the keyboard, focus stays on **Stop Run** after a failure, so Enter tries again. The notice goes away when you do, or once the run finishes, such as when it ended on its own just as you selected **Stop Run**. While the run still goes, it stays through a reload.

## 7. Follow a run with a hook

A hook is what a workflow's run sets off when it finishes, fails or waits on you. It either notifies you or starts another workflow on the run's final output. Say a Draft workflow writes a reply and a Review workflow checks it: a hook on Draft that starts Review when a run finishes saves you starting Review by hand.

1. Open a saved workflow and select the **Hooks** tab beside **Steps**. A workflow you haven't saved yet has no tabs. The card lists each hook in words, such as **When a run finishes, notify you** or **When a run fails, start Review**, and reads **No hooks yet.** when there's none. That list comes from `hook.list`.
2. Select **Add a Hook**. Under **When a run**, pick **Finishes**, **Fails** or **Waits on you**. Under **Then**, pick **Notify me** or **Start a workflow**.
3. With **Start a workflow**, pick it under **Workflow to start**. The hint under it says what holds: the new run starts on this run's final output, its G2 and G3 calls still wait for you unless a playbook pre-authorizes them, since no standing approval carries over, and a chain of runs started by hooks stops after 4. Leave the workflow unpicked and the save stops, with the reason in red under **Workflow to start**.
4. Select **Save Hook**. That calls `hook.save`, and the hook shows in the list. **Edit** opens it to change, and **Remove** deletes it through `hook.remove`. Deleting either workflow a hook names deletes the hook too.

A run a hook started says so at the top of its page, such as **Run 12, started by hook 3 after run 11**, so you can follow a chain back to the run that set it off.

A notify hook shows a system notification titled Synevyr, such as **Draft run 11 finished.** The desktop app follows `hook.watch` and shows each `hook.notified` notice as it comes, so a notification needs the Synevyr app open, in its window or in the menu bar or tray. With the app quit, no one sees it, and it isn't shown later.

## 8. Delete a workflow

Open the workflow and select **Delete**, then **Delete Workflow**. That calls `workflow.remove`. Its past runs stay in **Runs**. **Cancel** takes the place where **Delete** was, at the right edge of the card, with **Delete Workflow** to its left, so a second click where you first clicked cancels instead of deleting, while a double click on **Delete** leaves both open. A double click on **Delete Workflow** deletes it once: the second click does nothing, whether it lands while the delete goes through or on **Workflows** once that page has opened. From the keyboard, focus moves to **Cancel** when **Delete Workflow** appears, and back to **Delete** if you cancel, as it does on every page with a **Delete** card.

## What's next

**Agents** lists every controller that has started a run, from this app to your own agents. An agent connects to the same local socket, starts runs with `workflow.run`, follows them with `run.watch`, so it never has to poll, and sends a running run instructions with `run.steer`.

## Keywords

workflows, workflow, steps, model step, Who does it, step playbook, playbook, role, approval, approve, reject, approval after quitting, quit, run, runs, run history, stop a run, cancel, controller, agents, human in the loop, tool call, tool call card, decline a tool call, save error, field turns red, needs a name, name already saved, rename a workflow, hidden character, hidden characters in step output, hidden characters in the run input, Input card, run input, U+202E, Windows line endings, couldn't reload the run, couldn't load the run, couldn't stop the run, stop notice clears when the run finishes, reload retry, reloads never stack, live update wins over a slow reload, Synevyr restarts, Cancel in place, double click, double click on Approve, Remove step, Waiting for the model to write, description one line, couldn't be found, model not connected, waiting step output, step playbook on the run page, tool call waiting after quitting, same model after a restart, provider removed while waiting, Move up, Move down, reorder steps, keyboard focus, Cancel focus, Delete Workflow, double click on Delete Workflow, double click on Delete, Approvals count, stop a waiting run, Goal, step goal, what this step should achieve, Add a Model Step, Add an Approval, approval checkpoint, Stop Run on Runs, Stop Run on Home, couldn't stop run, focus after Stop Run, workflow.save, workflow.run, run.watch, run.approve, run.steer, goal met, run_goal_met, turns per step, turn limit, max_turns, keep working until the goal is met, didn't report the goal met, approve and let it run, standing approval, run on its own, ran on your standing approval, send an instruction, steer a run, instruction while it runs, stop a running tool, Send an Instruction, Take Back, taken back, the model read your instruction, couldn't send the instruction, The model reports the goal met, goal summary, Ran without asking, approval name, name an approval, goal check, second model's check, Met, Not met, Couldn't check, not proof, hooks, hook, Hooks tab, Add a Hook, Save Hook, when a run finishes, when a run fails, waits on you, notify me, start a workflow, chain of runs, depth limit, started by hook, system notification, app must be open, hook.list, hook.save, hook.remove, hook.watch, hook.notified
