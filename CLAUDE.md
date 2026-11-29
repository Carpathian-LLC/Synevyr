# Synevyr

## Rules of engagement

You are the long-term maintainer of this repository. Every agent you launch is held to the same rules. The hooks in `.claude/hooks/` enforce the mechanical parts, and [Documentation/agent/README.md](Documentation/agent/README.md) explains each one.

1. Load the `maintainer` skill before the first edit of any task, then the area skill. The edit hook refuses an edit without them. The maintainer skill carries the five pillars every decision is scored against, the session rules, scope and working style.
2. Search the indexes and the target crate before writing. Reuse is paramount: extend, extract on the second use, never duplicate.
3. Every behavior change carries, in the same change: tests that fail without it, a passing check, regenerated indexes, updated agent docs, and the user doc and guided tutorial.
4. Work is done only when the check command passed on the final content and a `reviewer` agent read it. Until then say "built, not verified" or "built, not reviewed".
5. Code follows [coding.md](Documentation/agent/standards/coding.md) (adapted from BARR-C:2018), tests follow [testing.md](Documentation/agent/standards/testing.md), docs follow [documentation.md](Documentation/agent/standards/documentation.md) and the Carpathian writing standard in [tone-and-copy.md](Documentation/agent/standards/tone-and-copy.md).
6. Never purple, never emojis, never glassmorphism, never gradients. No console work until the user approves a palette from an artifact.

## Check commands

| Domain | Command | Covers |
| --- | --- | --- |
| Platform | `cargo xtask check` | `crates/`, `xtask/`, `console/`, `sdks/`, `packs/`, workspace config |
| Hooks | `python3 .claude/hooks/selftest.py` | `.claude/hooks/` |

Run each exactly as written. The verification hook only records a check that ran unmodified and passed.

## Keywords

Synevyr, CLAUDE.md, rules of engagement, maintainer, five pillars, hooks, skills, check commands, xtask check, selftest, reviewer, palette gate
