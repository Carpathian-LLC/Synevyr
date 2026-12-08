---
name: testing
description: How Synevyr behavior is tested. Load before writing or changing any test, a tests.rs module, a crate's tests/ folder, crates/testkit, a fuzz target, or a hook test, and before deciding a change is covered. Covers which test each kind of behavior needs, fixtures, determinism, mutation testing and executable tutorials.
---

# Testing

The full rules are in `Documentation/agent/standards/testing.md`. This is the working checklist.

## For every behavior change

1. Write the test first and watch it fail for the reason you expect. A test that never failed proves nothing.
2. Pick the layer by what the behavior is:
   - Logic inside one module: a unit test in that module's `tests.rs`.
   - A crate's public behavior: an integration test in the crate's `tests/`.
   - A protocol method: a conformance test covering success, every error, cancellation and progress.
   - Policy, routing, parsing or anything with a large input space: a `proptest` property.
   - Anything that parses untrusted bytes: a fuzz target.
   - A CLI command: an end-to-end test of the shipped binary against a temp daemon, through `assert_cmd`.
   - A tutorial step: the tutorial itself, executed by `trycmd`.
   - A console screen: an end-to-end browser test in `console/tests/`, which also produces the screenshot the docs use.
3. Name it `<unit>_<condition>_<outcome>`, so a failure reads as a sentence.
4. Reuse fixtures from `crates/testkit` (temp daemon, fake provider, fake website, fake MCP servers, controlled clock). A fixture written twice gets moved there. Console test helpers live in `console/src/test-support.tsx` under the same rule.

## Rules that keep tests honest

- No sleeps. Control time with `tokio::time::pause` or the testkit clock.
- No network and no live provider. Use the testkit fake.
- No ignored test without `#[ignore = "reason"]`.
- A surviving mutant from `cargo mutants` is a missing test or dead code. Add the test or delete the code.

## Hooks

Hook tests live in `.claude/hooks/tests/` and run with `python3 .claude/hooks/selftest.py`. A test that runs a hook or touches git builds its own temp repo and hook state through `support.RepoCase`.

## Keywords

testing, tests, unit test, integration test, conformance, protocol test, proptest, property test, fuzz, trycmd, tutorial test, testkit, fixtures, mutation testing, cargo mutants, determinism, no sleep, hook tests, selftest
