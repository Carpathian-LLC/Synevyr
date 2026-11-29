# Synevyr testing standard

Every behavior Synevyr has is covered by a test that fails when the behavior breaks. That's the whole rule. The rest of this page is how to meet it without slow, flaky or self-confirming tests.

## 1. What "covered" means

A behavior is covered when a test exercises it and would fail if it changed. Line coverage doesn't prove that: a line can run under a test that checks nothing about it. Synevyr uses two checks instead.

- **Test first.** Write the test, run it, and watch it fail for the reason you expect, before writing the code. A test that has never failed has never proven anything.
- **Mutation testing.** `cargo mutants` changes the code in small ways (flipping a comparison, deleting a statement, returning a default) and reruns the tests. A mutant that survives is either behavior no test checks or code nothing needs. Add the test, or delete the code. Run it on the files you changed; CI will run it on every changed file once CI exists. The Python hooks get the same treatment by hand: when they were built, a mutation that no test caught exposed a check in `verification.py` that could never change the outcome, and it was deleted.

Line coverage from `cargo llvm-cov` is reported in CI as information, never as a target.

## 2. Which test a behavior needs

| Behavior | Test | Lives in |
| --- | --- | --- |
| Logic inside one module | Unit test | The module's `tests.rs` |
| A crate's public behavior | Integration test, public API only | The crate's `tests/` |
| A protocol method | Conformance test: success, every error variant, cancellation mid-flight, progress for anything long, version negotiation | `crates/daemon/tests/` |
| Policy, routing, budgets, region rules | Property test with `proptest`: the rule holds for every generated input, including the fail-closed cases | The owning crate's `tests/` |
| Anything that parses untrusted bytes (protocol frames, plugin manifests, pack files) | Fuzz target with `cargo fuzz`, plus a unit test for every crash it ever found | `fuzz/` in the owning crate |
| A CLI command | End-to-end: a temp daemon on a temp socket and the shipped binary, through `assert_cmd` | `crates/cli/tests/` |
| A tutorial step | The tutorial itself, executed by `trycmd` | `Documentation/user/tutorials/` |
| A console screen | End-to-end browser test, which also produces the screenshot the docs use | `console/tests/` |
| A hook | `unittest` against a temp repo built by `support.RepoCase` | `.claude/hooks/tests/` |

## 3. Shared fixtures

Fixtures live in one crate, `crates/testkit`, used only as a dev-dependency:

- a daemon started in-process on a temp socket, torn down at the end of the test
- a fake model provider that returns scripted responses and records what it was sent
- a controlled clock, so tests about expiry, budgets and timeouts never wait
- builders for policies, agents, roles and engagements

A fixture written in a second test file gets moved into `testkit` in the same change.

## 4. Rules that keep tests honest

- **Names read as sentences:** `<unit>_<condition>_<outcome>`, such as `router_eu_only_workload_with_no_eu_endpoint_fails_closed`.
- **No sleeps.** Control time with `tokio::time::pause` or the testkit clock.
- **No network and no live provider.** Use the testkit fake. A test that needs the internet is a test that fails on a plane.
- **No shared state between tests.** Each test builds its own daemon, temp directory and keychain namespace.
- **Every skipped test says why:** `#[ignore = "reason"]`. A bare `#[ignore]` fails review.
- **Assert on behavior, not on implementation.** A test that breaks when a private function is renamed is testing the wrong thing.
- **One reason to fail per test.** If a test needs a paragraph to explain its failure, split it.

## 5. What `cargo xtask check` runs

In order, stopping at the first failure:

1. In `console/`: Prettier's check, ESLint, `tsc --noEmit` and the Vitest unit tests, then the bundle. It runs first because the desktop app embeds the bundle when it compiles.
2. `cargo fmt --check`
3. `cargo clippy --workspace --all-targets` with warnings denied
4. `cargo test --workspace`, including doc tests and executed tutorials
5. `cargo xtask index --check`: the function and method indexes match the source
6. `cargo xtask docs --check`: every doc ends with Keywords, every tutorial opens with `covers:`, and every CLI command and protocol method is in a tutorial's `covers:` list
7. The crate boundaries in [repository-layout.md](repository-layout.md) section 3 hold
8. `cargo deny check`: licenses, advisories, duplicate versions and crate sources

Each gate lands with the code it checks. Today's `xtask/src/check.rs` runs all eight. Gate 5 checks both indexes, and gate 6 holds every protocol method to the `covers:` rule. Still to land: executing tutorials under `trycmd` in gate 4, the `covers:` rule for CLI commands in gate 6, and end-to-end browser tests for console screens in gate 1. A test in `xtask/src/check/tests.rs` pins the order and each gate's command.

There's no CI yet: no `.github/` workflow exists. When it lands, it runs the same command on all six release targets, plus `cargo mutants` on changed files and a short fuzzing pass on every target.

## Keywords

testing standard, tests, coverage, behavior coverage, test first, mutation testing, cargo mutants, line coverage, llvm-cov, unit tests, integration tests, conformance tests, protocol tests, proptest, property tests, fuzzing, cargo fuzz, end-to-end, assert_cmd, trycmd, tutorials, testkit, fixtures, fake provider, controlled clock, no sleep, ignore reason, xtask check, CI
