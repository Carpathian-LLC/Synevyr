# Using Synevyr

Synevyr runs on your machine and decides where each AI request goes: a local model or a remote provider. Today that's the Synevyr core: the daemon that holds your providers and their keys, the Synevyr app, and the `synevyr` command. Region rules and the Synevyr agent, an assistant you'd start with `synevyr agent`, aren't built yet.

Already have an agent you like, such as OpenClaw or your own? Point it at the core's local socket, and it reaches the same providers and runs the same workflows.

This is the documentation for using Synevyr. Every feature gets a guided tutorial here. The tutorials aren't run against the product automatically yet, so if a step doesn't match what you see, the tutorial is wrong and worth reporting.

## What's here

| Section | What it gives you |
| --- | --- |
| Getting started | Install Synevyr and route your first request |
| Guides | The concepts: what the daemon is, how routing decides, what a pack is, how engagements limit a tool |
| Tutorials | One guided, step-by-step walkthrough per feature |
| Visuals | Diagrams of how the harness and the core platform fit together |

## Tutorials

- [The Synevyr app](tutorials/desktop-app.md): open the app, connect any AI platform, and ask a model from one window.
- [Workflows](tutorials/workflows.md): chain models and approvals, run them, and approve what they produce before it goes on.
- [Your first answer through Synevyr](tutorials/first-answer.md): install the command, start the daemon, connect any AI platform, and stream an answer from a model.

The other sections are added with the first feature they describe.

## Keywords

using Synevyr, user documentation, Synevyr agent, Synevyr core, bring your own agent, getting started, install, guides, tutorials, guided tutorials, visuals, diagrams, routing, daemon, packs, engagements
