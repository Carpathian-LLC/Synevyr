---
covers:
  - run.list
  - run.get
  - run.watch
  - run.changed
  - run.approve
  - run.cancel
  - run.steer
  - run.delete
  - run.clear
---

# Runs

A run is one trip through a playbook's Plays, through one Play, or through a [workflow](workflows.md). Say Port Testing holds the Plays Read ports, Wait for my OK and Fuzz ports: a run of it reads the ports, stops until you give your OK, then fuzzes. Each model Play is told which step of the run it is, the task you started the run with, and what the Play before it wrote, so it starts the work without asking which run you mean. Synevyr keeps what each Play wrote and shows you where every run stands, so you can follow it, give your OK, send the model a new instruction, or stop it.

Any agent connected to Synevyr can start and follow runs too. The app is one controller and your own agents are others, and every run records which one started it.

You need the Synevyr app open with at least one provider connected, and a playbook with Plays. [Playbooks](playbooks.md) shows how to add Plays.

## 1. Start a run

Open **Runs** and choose **New Run**. Pick a workflow or a playbook from this workspace in the row of choices at the top. A map of what will run opens under it: a playbook's Plays in order, or a workflow's boxes with their arrows, laid out as you drew them. For a playbook with more than one Play, **Plays** starts at **Every Play**; pick one Play there to run it alone, and the map shows only that Play. Drag the map's empty space to move around it, and use **Zoom In**, **Zoom Out** or **Fit to View** to see more or less. Paste what the first Play should work on in **Input** and select **Start Run**. A playbook run calls `playbook.run` and a workflow run calls `workflow.run`. Each starts the run in the background and answers at once with its number, so the app opens the run straight away. Each Play the run goes through is one step on the run's page.

Leave the input blank and nothing starts: **The run needs an input for the first step to work on.** shows in red under **Input**, and goes away as you type.

### Let it go without stopping

Each Play's box on the map has a **Runs on Its Own** switch. Turn the one on **Fuzz ports** on and that Play doesn't stop for you in this run: a Wait for my OK passes on its own, and a model Play runs every tool call without asking, at every grade. **Run Without Stopping** turns them all on. That sends the Plays' names in `automatic` with `playbook.run`. A Play saved to run automatically shows **Always Runs on Its Own**, already on. Every switch starts off unless you saved it on, and you decide each time.

On the run's page, a step that went this way says so beside its status: **Passed automatically** for a Wait for my OK, and **Runs automatically** for a model step. Each tool call it made reads **Ran without asking, since this Play runs automatically.** **Stop Run** still stops it at any point, as step 6 shows.

### Let each step keep working until its goal is met

By default each model step answers once: the model reads the playbook's instructions, the Play's instructions and the input, writes, and the run moves on. To let a step keep going until its goal is met, set **Turns per step** before you select **Start Run**. A turn is one reply from the model, so a limit of 10 lets a step search, read, and write over up to ten replies. That sends `max_turns` with `playbook.run`. Leave it blank and each step answers once.

With a turn limit, each model step is offered one more tool, `run_goal_met`. The model calls it with a short summary once it judges the goal met. A reply that calls no tool goes back to the model with a reminder to keep going. Each tool call still asks you first when its grade says so.

Before the step ends, a second model checks the claim. It gets no tools and none of the step's conversation, only the goal, the input, what the model wrote and its summary, and it answers met or not met with a reason. When it says met, the step ends. When it says not met and turns are left, its reason goes back to the model, which keeps working and can report again. When it says not met on the last turn, the step fails with **The model reported the goal met on its last turn, but a second model's check found it not met:** and the reason. When the check can't be made, because the request failed or the answer couldn't be read, the step ends on the model's own report and is never counted as met.

In place of that call's card, the step shows a box headed **The model reports the goal met** with the model's summary under it, hidden characters marked. Under it, **A second model's check** reads **Met**, **Not met** or **Couldn't check**, with its reason under the verdict, hidden characters marked. Met and not met are that second model's reading, not proof. Couldn't check says nothing checked the goal. Neither the report nor the check lets the run do more than it could before. Read the step's output before you rely on it.

If the model uses up its turns without reporting the goal met, the step fails with **The model didn't report the goal met in 10 turns, so the step stopped. Raise the turn limit, or split the goal into smaller steps.** and the run stops there. A model that can't call tools can't report a goal met either, so a run with a turn limit on one fails at that step and says to pick a model that can, or to run without a turn limit.

Enter anything but a whole number from 1 to 64 and nothing starts: **Enter a whole number from 1 to 64, or leave it blank.** shows in red under **Turns per step**, and goes away as you type. An agent that sends `max_turns` outside that range gets **A run takes 1 to 64 turns a step.** from Synevyr itself.

## 2. Follow it

The run page shows the same map, and it fills in as the run goes. It uses `run.watch`, which sends a `run.changed` update every time a step starts, writes, or finishes. Each box shows where it stands, such as **Done**, **Working** or **Needs you**, and how long it took, and an arrow turns green once the run has gone along it. The box that's working or waiting on you is picked for you; select any other box to read it instead, and it stays picked as the run goes on. Beside the map, the picked box's card shows its status, the playbook it works in, such as **Researcher playbook**, which model answered, or the one it'll ask while it hasn't started, how long it took, its output as the model writes it and after, and a card for each tool call the step made. A workflow's box the run hasn't reached yet says **This box hasn't started yet.**, and once the run ends, **This box didn't run.** A step waiting on a tool call keeps what the model wrote before the call in view under the card, so you can read what it set out to do before you decide. The bar at the top counts steps done.

A model can write characters that don't show on screen, such as one that flips the text after it to read right to left, so what you read isn't what the next step gets. The run page shows each one as a small marked code in the place it sits, such as `U+202E`, in a step's output and in the finished run's summary, and keeps the model's line breaks as it wrote them, Windows line endings included, which show as plain line breaks. The **Input** card marks them the same way in what the run started from, since a connected agent can start a run with text you never typed. A running step reads **Waiting for the model to write...** until there's output to show. A Windows line ending can arrive split across two pieces, so a carriage return at the very end waits for the next piece before it shows, and a step whose output so far is only that still reads **Waiting for the model to write...**.

Closing the window doesn't stop the run, because Synevyr keeps running in the menu bar or tray until you quit it. Open **Runs** to find it again; that list comes from `run.list`, and each run page from `run.get`. Pass `playbook` to `run.list` and it lists only that playbook's runs.

## 3. Give your OK or say no

When a run reaches a Wait for my OK, it waits. The **Approvals** count in the sidebar goes up, and **Home** lists it under **Needs you**. A model step's tool call that asks you first, such as fetching a web page, waits there too, with **Approve** and **Decline** on its card, as [Tools models call](tools.md) shows.

Open it from either place. You'll see exactly what the steps above produced. Select **Approve** to send it on to the next step, or **Reject** to end the run as failed. Both call `run.approve`. The **Approvals** count goes down as soon as your decision goes through. On **Approvals**, keyboard focus then moves to the same button on the next run waiting, or on the one above when you decided the last, and to the page's **Approvals** heading when nothing is left. A double click on **Approve**, **Reject** or a call's **Decline** decides one run: the second click does nothing, so it can't decide the next run, which moves up into its place.

The run's own page reloads the run every two seconds while it waits, and again when you decide there. A reload never starts while another is still on its way, so a slow answer can't land after a newer one and take the page back a step. When a live update arrives while a reload is on its way, the page keeps the update and drops that reload's answer, which may be older, and the next reload loads the run again. If the page loses touch with Synevyr, such as while Synevyr restarts, **Couldn't reload the run.** shows at the top with the reason, or **Couldn't load the run.** when the run hadn't shown yet. Every two seconds the page loads the run again and picks its live updates back up. The notice stays put, without blinking, until both go through, then goes away on its own, even when the run has moved on by then.

A wait for your OK lasts as long as you need. Quit Synevyr while a run waits and it's still waiting when Synevyr opens again, still in the **Approvals** count, and approving it picks the run up at the next step. If Synevyr quits just as you select **Approve** or **Reject**, your choice may not go through. The run is then still waiting when Synevyr opens again, so decide again there. It stays in the list from `run.list` too, however many runs have started since. Quitting does end a run in the middle of a model step, because a half-written reply can't be picked back up. That run shows as failed with "Synevyr stopped while this run was going."

A model step waiting on a tool call is different: it keeps waiting when Synevyr quits, and when you approve the call it goes on where it stopped. It goes on with the model that began it and the tools it was offered then, even if you changed the playbook since, because only that model can pick up the work it started. If you removed that model's provider in the meantime, the run fails as Synevyr opens, before the call asks you anything, and says why, such as **Research: The step began on llama3.2 at ollama, and ollama is no longer connected, so it can't go on. Run the playbook again to start it on a connected model.** Run the playbook again and the step starts afresh on a model that's connected.

Only add a Wait for my OK where it matters, such as before anything leaves your machine. A run that stops for every small step teaches you to approve without reading.

## 4. Approve once and let it run

A step that works over several turns may call the same tool many times, such as fetching one page after another. On a waiting call's card, select **Approve and Let It Run** instead of **Approve**. The button sits between **Approve** and **Decline** on the run's page and on **Approvals**, and the card's hint says what it does. That calls `run.approve` with `standing` set: the call runs, and the run's later calls of the same tool go ahead without asking, up to 16 of them. Each of those cards reads **Ran without asking, on your standing approval.** If Synevyr refuses, the card says why, such as **Couldn't approve web.fetch.** followed by the reason, and the call keeps waiting.

Some calls still ask:

- A tool at G3 asks every time unless you put it on Auto, and its card has no **Approve and Let It Run**. An integration's tools start at G3. Raise a tool to G3 while the run goes, and its calls ask again from the model's next turn.
- A call of another tool asks the first time, as any call would.
- After 16 calls of the tool, the next one asks again. Approve it the same way for 16 more.
- A Wait for my OK always asks, unless its Play runs automatically.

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

## 7. Delete old runs

Every run belongs to a workspace: a run starts in the workspace you're in, and you can't start one until you have a workspace. **Runs** lists the runs in the workspace you're in, newest first. Switch workspaces at the top of the sidebar to see another one's runs. **Approvals** and the count beside it work the same way.

To delete one finished run, select **Delete** on its row, then **Delete Run**. That calls `run.delete`, which deletes the run and what each step wrote. A run that's still going or waiting on you has **Stop Run** instead, so stop it first. If the delete doesn't go through, **Couldn't delete run 7.** shows with the reason.

To delete every finished run in the workspace at once, select **Clear History** at the top of **Runs**, then **Delete Finished Runs**. That calls `run.clear`. Runs still going or waiting on you stay. **Clear History** shows only when there's a finished run to delete. A deleted run can't be brought back, but a skill a run made stays.

Deleting a workspace stops its runs first, then deletes them with it. When you delete your last workspace, **Approvals** goes back to no count.

## What's next

**Agents** lists every controller that has started a run, from this app to your own agents. An agent connects to the same local socket, starts runs with `playbook.run` or `workflow.run`, follows them with `run.watch`, so it never has to poll, and sends a running run instructions with `run.steer`. [Workflows](workflows.md) shows how to run one playbook after another. A workflow's run shows on **Runs** under the workflow's name, and each playbook it ran is a step with **Open Run**, which opens that playbook's own run.

## Keywords

runs, run, run history, Runs page, start a run, New Run, run map, Runs on Its Own, Always Runs on Its Own, pick a box, Zoom In, Zoom Out, Fit to View, This box hasn't started yet, Every Play, run one Play, Start Run, Input, follow a run, approve, reject, Wait for my OK, approval after quitting, quit, stop a run, cancel, controller, agents, human in the loop, tool call, tool call card, decline a tool call, hidden characters in step output, hidden characters in the run input, Input card, run input, U+202E, Windows line endings, couldn't reload the run, couldn't load the run, couldn't stop the run, stop notice clears when the run finishes, delete a run, Delete Run, Clear History, Delete Finished Runs, delete run history, runs in this workspace, couldn't delete run, run.delete, run.clear, reload retry, reloads never stack, live update wins over a slow reload, Synevyr restarts, double click on Approve, Waiting for the model to write, model not connected, waiting step output, step playbook on the run page, tool call waiting after quitting, same model after a restart, provider removed while waiting, Approvals count, stop a waiting run, Stop Run on Runs, Stop Run on Home, couldn't stop run, focus after Stop Run, playbook.run, run.list, run.get, run.watch, run.changed, run.approve, run.cancel, run.steer, goal met, run_goal_met, turns per step, turn limit, max_turns, keep working until the goal is met, didn't report the goal met, approve and let it run, standing approval, ran on your standing approval, send an instruction, steer a run, instruction while it runs, stop a running tool, Send an Instruction, Take Back, taken back, the model read your instruction, couldn't send the instruction, The model reports the goal met, goal summary, Ran without asking, goal check, second model's check, Met, Not met, Couldn't check, not proof, Run Without Stopping, run automatically, automatic, Passed automatically, Runs automatically, ran without asking since this Play runs automatically, workflow runs, Open Run, workflow.run
