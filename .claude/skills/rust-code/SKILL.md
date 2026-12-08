---
name: rust-code
description: How Synevyr Rust is written. Load before editing any .rs file, a Cargo.toml, .rustfmt.toml, .clippy.toml or .deny.toml, before adding a dependency, and before extracting shared code. Covers crate boundaries, module and function limits, errors, naming, output and logging, and the reuse check.
---

# Rust code

The full rules, each with its enforcer, are in `Documentation/agent/standards/coding.md`. This is the working checklist.

## Before writing a function

1. Search `Documentation/agent/indexes/functions.md` and the target crate for something that already does it.
2. Decide which crate owns it using the dependency rules in `repository-layout.md`. Shared code goes in the lowest crate both callers depend on, never in a `utils` module.
3. If the write hook reports a duplicate name, read the other function. Same job: call it or extract, then delete your copy.

## While writing

- Under 60 lines per function, at most five parameters, under 400 lines per file. Split by responsibility.
- Unit tests go in the module's `tests.rs` behind `#[cfg(test)] mod tests;`, never inline.
- No `unwrap`, `expect`, `panic!`, `todo!`, `dbg!` or indexing that can panic. Return the crate's typed error.
- Exceptions are `#[expect(lint, reason = "...")]`, never `#[allow]`.
- Numbers with meaning are named constants. Units are types (`Duration`, newtypes), never bare integers.
- Terminal output only through `crates/cli/src/output.rs`, or `xtask/src/output.rs` for the repo's tooling. Everything else uses `tracing`.
- `info` and above from Synevyr's crates go to `daemon.log` in the home folder, which the user reads and may send to someone. A field or message at those levels never holds a prompt, a reply, a key, a token, an environment value or a URL with credentials. Pass text a provider or server sent through `Secret::excerpt` or the integration's `Scrubber` first, and test that the secret reaches the log blanked, through `daemon_log::capture::Capture`. Coding standard section 11 has the rule.
- No `unsafe` without a reviewed `#[expect]` on the narrowest module or function that holds it, never the whole crate, and a `// SAFETY:` line above each block.
- Every public item gets a `///` doc comment held to the writing rules.

## Before reporting

Run `cargo xtask check` exactly as written. It runs fmt, clippy, tests, the index and docs checks, and cargo deny. If `cargo` is not on PATH, say so; do not claim the check ran.

## Keywords

rust, crate, module, function length, file length, cargo, clippy, rustfmt, errors, thiserror, unwrap, expect, expect attribute, allow, constants, newtypes, tracing, daemon log, daemon.log, secrets in logs, Scrubber, output module, unsafe, dependencies, reuse, duplicate function, xtask check
