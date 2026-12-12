# Building Synevyr

This is the documentation for people and agents building Synevyr. It holds the decisions behind the system, the standards every change is held to, and the generated indexes you search before writing code. The rules here are enforced by the hooks in `.claude/hooks/`, so an agent working in this repo meets them whether it remembers them or not.

## Rules of engagement

Every change, by anyone, follows the same path:

1. **Search first.** Check [indexes/](indexes/README.md) and the crate you're about to touch. Extend what exists.
2. **Read the standard and load the skill for the area.**
3. **Write the failing test first**, then the code.
4. **Finish in the same change:** tests, a passing `cargo xtask check`, regenerated indexes, updated agent and user docs, and the feature's guided tutorial.
5. **Get an independent review.** A `reviewer` agent reads every changed file at its final content. Until then the work is built, not reviewed.

## Standards

| Standard | Covers |
| --- | --- |
| [coding.md](standards/coding.md) | Format, lints, names, size limits, reuse, errors, security, the finish line. Adapted from BARR-C:2018 |
| [testing.md](standards/testing.md) | Which test each behavior needs, fixtures, mutation testing, what the check runs |
| [documentation.md](standards/documentation.md) | The two audiences, structure, guided tutorials, visuals, keeping docs current |
| [tone-and-copy.md](standards/tone-and-copy.md) | The Carpathian writing standard |
| [repository-layout.md](standards/repository-layout.md) | Folders, crates, and which crate may depend on which |

## Design

| Document | Covers |
| --- | --- |
| [architecture.md](design/architecture.md) | Process boundaries, the core and the Synevyr agent, IPC, extension model, security defaults, packaging |
| [palette.md](design/palette.md) | The console palette in use (Lake Blue) and the options it was chosen from |
| [logo.md](design/logo.md) | The master logo files in `design/logo/`, their colors, and how the sidebar logo, app icons and tray icon are cut from them |
| [releasing.md](design/releasing.md) | `cargo xtask release` for the signed, notarized macOS disk image, the variables it reads, the version and build number, and uploading each platform's installer to Carpathian's store |
| [networking.md](design/networking.md) | Transports, pairing, relays, DDoS and firewall, agent egress |
| [agent-rbac.md](design/agent-rbac.md) | Agent identity, roles, permissions, delegation, offboarding |
| [action-classification.md](design/action-classification.md) | Consequence grading and approval gates |
| [global-compliance.md](design/global-compliance.md) | Jurisdiction, residency, export control, sanctions |
| [openclaw-hermes-overview.md](design/openclaw-hermes-overview.md) | What the incumbents do well |
| [wishlist.md](design/wishlist.md) | The documented failures this design answers |

## How the enforcement works

| Hook | When it runs | What it does |
| --- | --- | --- |
| `session_start.py` | Session start | Reports the branch, uncommitted work, the Rust toolchain and the palette gate |
| `guard_bash.py` | Before a shell command | Refuses staging, committing, discarding uncommitted work, service control and bulk auto-fixes |
| `guard_edit.py` | Before a file write | Enforces the layout, no plans on disk, and the palette gate |
| `check_write.py` | After a file write | Blocks writing-rule, Rust, console and doc-structure violations |

The hooks have their own tests: `python3 .claude/hooks/selftest.py`.

## Keywords

agent documentation, building Synevyr, rules of engagement, ROE, standards, coding standard, testing standard, documentation standard, tone, repository layout, design docs, logo, releasing, cargo xtask release, hooks, enforcement, skills, reviewer, finish line
