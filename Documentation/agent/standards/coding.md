# Synevyr coding standard

This is how Synevyr code is written. It applies to every crate, the xtask runner, the console and the hooks. Each rule names how it's enforced: by the formatter, a lint, a hook, or the reviewer. A rule nobody can check is a wish, so every rule here has a checker.

The standard takes its stance from BARR-C:2018, the Barr Group's Embedded C Coding Standard: style rules chosen to prevent bugs rather than to suit taste, written so a tool can check them. BARR-C is a C standard, so its rules are adapted here, not copied. Where the Rust compiler already enforces a BARR-C concern (variables initialized before use, no implicit narrowing, every case of a match handled), we rely on the compiler and say so. The limits below (line width, function length, file length) are Synevyr's own choices, not numbers quoted from BARR-C.

## 1. Format

One format, applied by tools, never argued in review.

| Rule | Enforced by |
| --- | --- |
| Rust is formatted by `rustfmt` with the repo's `.rustfmt.toml`: 100 columns, 4-space indent, Unix newlines, edition 2024 | `cargo fmt --check` in `cargo xtask check` |
| Every file is UTF-8 with LF line endings, a final newline, no trailing whitespace, and spaces for indentation | `.editorconfig`, rustfmt |
| Python hooks follow PEP 8 at 100 columns and use the standard library only | Reviewer |
| Console code is SolidJS and TypeScript in strict mode, formatted by Prettier, linted by ESLint with `eslint-plugin-solid`, and type-checked by `tsc --noEmit` | `cargo xtask check`, which runs all three in `console/` |
| One statement per line, braces on every block (Rust requires them) | rustfmt, compiler |

## 2. Lints

Lints are set once, in the workspace `Cargo.toml` under `[workspace.lints]`, and every crate inherits them with `[lints] workspace = true`. A crate never loosens a lint for itself.

| Lint | Level | Why |
| --- | --- | --- |
| `clippy::all`, `clippy::pedantic` | deny | The baseline. A pedantic lint is relaxed only in the workspace table, with a reason |
| `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, `clippy::todo`, `clippy::unimplemented`, `clippy::dbg_macro` | deny | The daemon never crashes on bad input. Failures are typed errors |
| `clippy::indexing_slicing` | deny | Indexing panics on a bad index. Use `get` and handle the miss |
| `clippy::as_conversions` | deny | Every numeric conversion is explicit and checked, with `From` or `TryFrom` |
| `clippy::wildcard_enum_match_arm` | deny | A new enum variant must be handled everywhere, so the compiler finds every site |
| `clippy::print_stdout`, `clippy::print_stderr` | deny | Terminal output has one home per binary that talks to a person: `crates/cli/src/output.rs` and `xtask/src/output.rs`. Those two carry the only exceptions |
| `clippy::allow_attributes`, `clippy::allow_attributes_without_reason` | deny | Exceptions are written `#[expect(lint, reason = "...")]`, so they're explained and expire when no longer needed |
| `clippy::too_many_lines` | deny, threshold 60 | A function longer than 60 lines is doing more than one job |
| `clippy::too_many_arguments` | deny, threshold 5 | More than five parameters means a missing type |
| `clippy::cognitive_complexity` | deny, threshold 15 | Deep nesting hides bugs. Extract, or return early |
| `missing_docs`, `clippy::missing_errors_doc` | deny | Every public item says what it does and how it fails |
| `unsafe_code` | deny | Code that needs `unsafe` gets a reviewed `#[expect]` on the narrowest module or function that holds it, never the whole crate, and each block carries a `// SAFETY:` comment on the line above |

Test code (a module's `tests.rs`, a crate's `tests/`, `crates/testkit`) may unwrap, because a panic is how a test fails.

## 3. Names

| Thing | Form | Example |
| --- | --- | --- |
| Crate | `synevyr-<area>`, folder `crates/<area>` | `synevyr-protocol` in `crates/protocol` |
| Module, function, variable | `snake_case` | `route_request` |
| Type, trait, enum variant | `UpperCamelCase` | `RoutingDecision` |
| Constant | `SCREAMING_SNAKE_CASE` | `MAX_RELAY_HOPS` |
| Function | Verb first, saying what it does | `select_endpoint`, not `endpoint_logic` |
| Boolean | A question | `is_expired`, `has_scope` |
| Value with a unit | A type, never a bare number | `Duration`, `ByteCount`, never `timeout: u64` |

Identifiers that cross the protocol (session handles, agent IDs, token IDs) are newtypes over an opaque value, never raw integers, so one kind of ID can't be passed where another is expected. URLs and logs carry hashed IDs, never sequential integers.

Never name a module `utils`, `helpers`, `common` or `misc`. Those names collect unrelated code. Name the module for the one responsibility it holds.

## 4. Structure and size

- **One responsibility per module.** A module is a file, `<module>.rs`. When it grows children or a `tests.rs`, they live in a folder of the same name beside it.
- **Files stay under 400 lines**, tests excluded. The write hook blocks a source file past that. Split by responsibility into sibling modules.
- **Functions stay under 60 lines** and take at most five parameters. The lints enforce both.
- **Unit tests live in the module's `tests.rs`**, declared as `#[cfg(test)] mod tests;`. Source files hold no test code, which keeps them short and lets the hooks tell test code from shipped code by its path.
- **Crate boundaries are law.** The dependency rules in [repository-layout.md](repository-layout.md) are checked by `cargo xtask check`. The harness (`crates/agent`) never depends on the daemon.

## 5. Reuse

Reuse comes first. Duplication fails every pillar, because a bug fixed in one copy stays in the other.

1. **Look before you write.** Before writing a function, search the function index (`Documentation/agent/indexes/functions.md`) and the crate it belongs in. The write hook flags a new function whose name already exists elsewhere.
2. **The second time, extract.** When you're about to write logic that exists, move it to the lowest crate both callers depend on, make it work for both, and delete the copy in the same change. Never extract at the expense of a security boundary: the harness must not gain access to daemon internals for the sake of sharing code.
3. **One vocabulary per concept.** If an enum, constant or catalog defines a set, read from it. A copied list drifts.
4. **No speculative code.** No layers, flags, options or abstractions without a caller today. Prefer deleting code to adding it.

## 6. Errors

- Each library crate defines one error enum in `error.rs` with `thiserror`. Every variant says what failed and carries the context a caller needs to act on it.
- Binaries (`crates/cli`, `xtask`) may use `anyhow` at the top level to report errors. Library code never does.
- No string-typed errors, and no error dropped silently. A discarded `Result` needs `let _ =` and a comment saying why dropping it is safe.
- An error message says what to do next when there's something to do. It never leaks a secret, a provider key, or another tenant's data.

## 7. Constants and configuration

- **No magic numbers.** Every number with a meaning is a named constant in the module that owns the concept, with a one-line comment saying why it has that value.
- **No fallback values for configuration.** A required value that's missing is a hard failure at startup. The write hook blocks `env::var(...).unwrap_or(...)`.
- **Behavior a user can change is a persisted setting**, shown in the console and the CLI, never an environment variable or a constant. New behavior defaults to off.

## 8. Comments and doc comments

- Every public item has a `///` doc comment: what it does, its errors, and any precondition.
- Inline comments explain why, in one line. No narration of what the code plainly does, no history, no sample values.
- No commented-out code. Delete it; git keeps it.
- Doc comments are prose, held to the writing rules in [tone-and-copy.md](tone-and-copy.md). The write hook checks them.

## 9. Async, concurrency and long operations

- The daemon runs on tokio. Nothing blocking runs on an async task; CPU-heavy or blocking work goes through `spawn_blocking`.
- Every long operation reports progress and can be cancelled, as the protocol requires in [architecture.md](../design/architecture.md) section 4. A function that can run long takes a cancellation token.
- Shared state has one owner: an actor task, or a single lock with a documented order. No lock is held across an `.await`.

## 10. Security

- Policy is enforced in the daemon, always. No check lives only in a client.
- Secrets live in the OS keychain behind one module, and travel in a `Secret<T>` wrapper that never prints, logs or serializes its contents.
- Input from the network, a plugin, a harness or a file is untrusted until it's parsed into a typed value. Parsers are fuzzed (see [testing.md](testing.md)).
- Only standard, published cryptography (see [global-compliance.md](../design/global-compliance.md) section 7.1). Never roll our own.
- Flag an unsafe practice the moment you see it, even outside the task, and say what it exposes. Never put detail that reveals a weakness into user-facing text or console code.

## 11. Output and logging

- Terminal output goes through `crates/cli/src/output.rs`, or `xtask/src/output.rs` for the repo's tooling. The hook and the lint both block `println!` anywhere else.
- Everything else logs through `tracing` with structured fields. Levels mean the same thing everywhere: `error` needs a human, `warn` is degraded but working, `info` is a state change, and `debug` and `trace` are for development.
- `info` and above from Synevyr's crates land in the daemon log, a file the user reads and may send to someone. A field or message at those levels never holds a key, a token, an environment value, a URL with credentials, a prompt or a reply. Pass text a provider or a server sent through `Secret::excerpt` or the integration's `Scrubber` first, and test that the secret reaches the log blanked, through `daemon_log::capture::Capture`. Prompts and replies belong in the model log alone. Architecture section 3 describes both logs.

## 12. Dependencies

- Every dependency is declared once, in the workspace `Cargo.toml` under `[workspace.dependencies]`, and crates inherit it. Versions are pinned.
- `cargo deny` checks licenses, advisories and duplicate versions as part of `cargo xtask check`.
- Add a dependency only after reading its documentation and confirming it builds on all six release targets. Prefer the standard library, then a crate already in the tree.

## 13. Indexes

The function index and the protocol method index in `Documentation/agent/indexes/` are generated from the source by `cargo xtask index` and never edited by hand. `cargo xtask check` fails when they're stale, so a change that adds, renames or removes a public function or a protocol method regenerates them in the same change.

## 14. The finish line

A change is finished when all of these hold:

1. The tests covering the new behavior fail without the change and pass with it.
2. `cargo xtask check` passes on the final content. The hooks record this.
3. The indexes are regenerated, and the agent docs, the user docs and the feature's tutorial are updated.
4. An independent reviewer agent has read every changed file at its final content. The hooks record this too.

Until all four hold, the work is described as built, not verified or not reviewed.

## 15. State and repair

- Every table in the daemon's state store is in BCNF with a clear candidate key, and declared `STRICT`. Structured data gets columns and tables, never a JSON blob. An entity-attribute-value design needs the user's approval first.
- Schema changes are migrations in the state module, applied by the daemon itself on startup. Nobody runs a migration by hand.
- Reconciliation and repair run automatically, such as a stale socket taken over or a key that failed to store rolled back. Never build a manual reconcile, sync or repair command, method or button.

## Keywords

coding standard, BARR-C, BARR-C 2018, Rust style, rustfmt, clippy, lints, workspace lints, naming, function length, file length, reuse, duplication, extract, errors, thiserror, anyhow, magic numbers, configuration, no fallback, comments, doc comments, async, tokio, cancellation, security, unsafe, secrets, logging, tracing, output module, dependencies, cargo deny, indexes, finish line, done, state store, BCNF, STRICT tables, migrations, EAV, reconciliation, automatic repair, unsafe practice
