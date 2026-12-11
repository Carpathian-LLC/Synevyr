# Using Synevyr

Synevyr runs on your machine and decides where each AI request goes: a local model or a remote provider. Today that's the Synevyr core: the daemon that holds your providers and their keys, the Synevyr app, and the `synevyr` command. Region rules and the Synevyr agent, an assistant you'd start with `synevyr agent`, aren't built yet.

Already have an agent you like, such as OpenClaw or your own? Point it at the core's local socket, and it reaches the same providers and runs the same playbooks.

New to Synevyr? Open **Tutorial** under **Platform** in the app's sidebar. It says in a line or two what each part is for: workspaces, playbooks, Plays, workflows, skills and the rest. Click **Open** on any part to go to it.

This is the documentation for using Synevyr. Every feature gets a guided tutorial here. The tutorials aren't run against the product automatically yet, so if a step doesn't match what you see, the tutorial is wrong and worth reporting.

## What's here

| Section | What it gives you |
| --- | --- |
| Getting started | Install Synevyr and route your first request |
| Guides | The concepts: what the daemon is, how routing decides, what a pack is, how engagements limit a tool |
| Tutorials | One guided, step-by-step walkthrough per feature |
| Visuals | Diagrams of how the harness and the core platform fit together |

## Tutorials

- [The Synevyr app](tutorials/desktop-app.md): open the app, connect any AI platform, and chat with its models from one window.
- [Runs](tutorials/runs.md): follow a playbook run as its Plays work, give your OK before it goes on, let it go on without asking for every call, and send the model an instruction while it works.
- [Your first answer through Synevyr](tutorials/first-answer.md): install the command, start the daemon, connect any AI platform, and stream an answer from a model.
- [Tools models call](tutorials/tools.md): let models read the clock, work out sums and fetch web pages, and approve each call that reaches past your machine.
- [Playbooks](tutorials/playbooks.md): give a chat a role, such as Writer, Researcher or Blue team, with its own instructions and the only tools it may call, and run its Plays in order, stopping for you or automatically.
- [Workflows](tutorials/workflows.md): run one playbook after another in a workspace, joined by arrows whose rules pick the path.
- [Skills](tutorials/skills.md): write down how your team does a job, such as triaging a phishing report, and include it in every playbook that does it.
- [Memories](tutorials/memories.md): keep facts a playbook carries into later answers, and decide which facts a model suggests are worth keeping.
- [Integrations](tutorials/integrations.md): connect your own MCP servers, on your machine or at an address, so models can call their tools once you approve.
- [Remote connect](tutorials/remote-connect.md): use this computer's Synevyr from carpathian.ai in a browser you pair with a 6-digit code, and add Carpathian's models to your model list.
- [Workspaces](tutorials/workspaces.md): let models keep files and run the Python they write, in a folder for each playbook, and see, read and clear what they left there.
- [Your Carpathian account](tutorials/carpathian-account.md): sign in to Carpathian from the app, apply for the Defense Team or Red Team level, and see which playbooks a level opens.

The other sections are added with the first feature they describe.

## Keywords

using Synevyr, user documentation, Synevyr agent, Synevyr core, bring your own agent, getting started, install, guides, tutorials, guided tutorials, visuals, diagrams, routing, daemon, packs, engagements, tools, tool calls, approvals, playbooks, roles, automatic Plays, workflows, arrow rules, skills, know-how, memories, facts a playbook keeps, integrations, MCP servers, workspaces, run code, Python, Carpathian account, sign in, access levels, apply, locked playbooks
