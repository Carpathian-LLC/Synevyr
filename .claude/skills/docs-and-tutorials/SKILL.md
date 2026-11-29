---
name: docs-and-tutorials
description: How Synevyr documentation is written and kept current. Load before writing or editing any markdown file, a README, a design doc, a user guide, a guided tutorial, a diagram, a doc comment meant for readers, or an error message. Covers the two audiences, the Carpathian writing standard, tutorial format, visual docs and the coverage rule.
---

# Docs and tutorials

The full rules are in `Documentation/agent/standards/documentation.md`, and the voice in `Documentation/agent/standards/tone-and-copy.md`. This is the working checklist.

## Pick the audience first

- `Documentation/agent/`: people and agents building Synevyr. Design decisions, standards, generated indexes.
- `Documentation/user/`: people using Synevyr. Getting started, guides, guided tutorials, visual explainers.

One audience per document. If you are explaining how the code works to a user, it belongs in a guide written for them, not a design doc.

## Writing

- Lead with the answer. Second person in user docs, contractions always, short sentences that vary.
- Define every term on first use with an example. Explain what it does for the reader before how it works.
- No em dashes, no emojis, no "real" or "actually", American spelling, no filler or marketing words. The write hook blocks these.
- No unsourced numbers. State the tradeoff honestly.
- End every file with `## Keywords`.

## Tutorials

- One guided tutorial per feature in `Documentation/user/tutorials/`, opening with front matter whose first key is `covers:`, listing the CLI commands and protocol methods it teaches.
- Numbered steps. Each step: what you are about to do and why, the exact command, and what you will see.
- `cargo xtask docs --check` fails when a protocol method appears in no tutorial's `covers:` list. The same rule for CLI commands, and running every command block under `trycmd`, haven't landed yet, so check each command and its output against the code by hand.

## Visuals

- Diagrams are Mermaid in the markdown, so the source is text, reviewable and diffable.
- Colors come from the approved palette only. Never purple.
- Console screenshots are produced by the end-to-end tests, never captured by hand, so they stay current.

## Keywords

documentation, docs, user docs, agent docs, audience, writing standard, tone, Carpathian voice, tutorial, guided tutorial, covers, trycmd, diagrams, Mermaid, visuals, screenshots, Keywords section, README, error messages
