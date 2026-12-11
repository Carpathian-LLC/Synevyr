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

- a daemon started in-process on a temp socket, torn down at the end of the test, with `TestDaemon::model_log` to stop it and read every line of its model log
- a fake model provider that returns scripted responses and records what it was sent. It streams each reply the way its wire format's provider does, so Anthropic's text comes in a content block of its own, numbered after any thinking block and before the calls. It comes with `FakeProvider::add_to` to connect it to a daemon through the `ollama` preset, `FakeProvider::add_through` to connect it through another preset, name or key, `FakeProvider::completions` for the body of each completion it was sent, `FakeProvider::hung_up` to wait for a client to hang up on a held reply, which fails the test when none does within ten seconds instead of hanging it, `FakeProvider::listing_held` to wait for a model listing it holds open, which fails within the same ten seconds when none arrives, `FakeProvider::reply_held` to wait for a `Reply::Hold` reply to stream its pieces and be held open, as a test of cancelling a request mid-answer does, `FakeProvider::without_tools` to answer every completion that offers no tools with one reply, as a goal check or a playbook review is answered, while completions with tools keep the script, `Reply::calls_then_answers` for a model that makes some calls and then answers, `Reply::six_sevens` for one that calls `math_calculate` once and then answers, and `call` for one call in a `Reply::Calls`
- `connected_daemon`, where a test of a chat or a run starts: a daemon, a client of it and a fake provider added to it, and `connected_daemon_through` for a fake on another wire format, preset, name or key. Both panic when their setup fails. Bind the daemon to `_daemon`, not `_`, or it stops at once
- readers of an outcome, which fail the test when it isn't the kind they read: `refusal`, `at` and `code` for an error the daemon refused with, `refusal_with_message` for its message too, `instructions_of` for the system message a playbook opens with, `watched` for a run once it rests, `conversed` for each call a chat made as it changed, deciding every call that waits the same way, `tools_offered` for the tools a model was offered, `results_sent` for the tool results it was sent, `assert_names_no_command` for text a window shows, which names no flag or command, and `assert_says_what_to_do_next` for an error that ends with the step to take and has no source
- a fake website, `FakeSite`, that serves the pages, redirects and error statuses a test gives it, along with a page sent compressed with gzip or brotli, a body that never ends, one cut off partway and a site that never answers, and records each request, for testing a web fetch without the network
- fake MCP servers for testing integrations: a scripted in-memory peer, the test binary started again as a local server, and a loopback HTTP server for both protocol eras that records each request. Its `FakeMcpHttp::hold_tool_listings` and `FakeMcpHttp::hold_tool_calls` hold each tool listing or tool call open, `FakeMcpHttp::listing_held` and `FakeMcpHttp::call_held` wait for one to arrive, and `FakeMcpHttp::call_dropped` waits for a client to hang up on a held call. Each wait fails the test within the same ten seconds as `FakeProvider::hung_up` instead of hanging it
- a controlled clock, so tests about expiry, budgets and timeouts never wait
- builders for policies, agents, roles and engagements

A fixture written in a second test file gets moved into `testkit` in the same change.

The console's Vitest helpers live in `console/src/test-support.tsx`: the run, step, tool call, playbook and skill builders, `noteOf` for the hint or error that describes a field, `markedIn` for an element's text with each hidden character mark it holds, `cardOf` and `groupOf` for the card or group a name heads, `cardElement` for that card's element itself, such as to pass to `markedIn`, `title` for the page's heading, `type` to fill a field by its label, `press` to click a button by its name and wait for the replies, with `save` for Save, `pressFocused` to focus a button and click it, as the keyboard does, for a test of where focus goes next, `specsSent` to record each `spec` a command is sent, `playsSent` for the name and kind of each Play in those specs, `refusing` to make a command refuse at a field, or at none when the field is `undefined`, `renderSidebar`, the getters for the sidebar footer and its Carpathian AI link, and the daemon fake. A helper written in a second console test file gets moved there in the same change.

The daemon fake lives in `console/src/test-daemon.ts`, which `test-support.tsx` re-exports. A screen test points the app's Tauri calls at it with one line, `vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));`, then sets each command's reply with `answer`, waits for replies with `settle`, counts calls with `callsTo`, and clears both in `beforeEach` with `resetDaemon`. Each reply reaches the screen as a fresh copy, made with `structuredClone`, the way the desktop app's calls cross from Rust, so a screen that reloads a list builds new objects and a test of where focus lands after a reload sees what the app does. The fake sits in its own file, which imports nothing from the app, because `test-support.tsx` imports the sidebar, and through it the module being mocked.

## 4. Rules that keep tests honest

- **Names read as sentences:** `<unit>_<condition>_<outcome>`, such as `router_eu_only_workload_with_no_eu_endpoint_fails_closed`.
- **No sleeps.** Control time with `tokio::time::pause` or the testkit clock.
- **No network and no live provider.** Use the testkit fake. A test that needs the internet is a test that fails on a plane.
- **Every wait on a fake has a limit.** A test that waits for a fake to see a request, a held call or a hang-up goes through `testkit`'s one bounded wait, so a daemon that never arrives fails the test with a message saying what it never did, instead of hanging the test binary. A should-panic test of such a wait runs on the paused clock with its own bound, so losing the limit fails it too.
- **No shared state between tests.** Each test builds its own daemon, temp directory and keychain namespace.
- **Every skipped test says why:** `#[ignore = "reason"]`. A bare `#[ignore]` fails review.
- **Assert on behavior, not on implementation.** A test that breaks when a private function is renamed is testing the wrong thing.
- **One reason to fail per test.** If a test needs a paragraph to explain its failure, split it.

## 5. What `cargo xtask check` runs

In order, stopping at the first failure:

1. `cargo xtask python`: fetches the pinned CPython for WASI into `target/python-wasi` unless a copy matching its SHA-256 is there already. It runs first because the desktop app ships the archive as a resource when it compiles, and the tests run code on it. It uses the network only while the archive is missing or doesn't match, and every test runs offline on the copy it keeps.
2. In `console/`: Prettier's check, ESLint, `tsc --noEmit` and the Vitest unit tests, then the bundle. It runs before anything compiles because the desktop app embeds the bundle when it compiles.
3. `cargo fmt --check`
4. `cargo clippy --workspace --all-targets` with warnings denied
5. `cargo test --workspace`, including doc tests and executed tutorials
6. `cargo xtask index --check`: the function and method indexes match the source
7. `cargo xtask docs --check`: every doc ends with Keywords, every tutorial opens with `covers:`, and every CLI command and protocol method is in a tutorial's `covers:` list
8. The crate boundaries in [repository-layout.md](repository-layout.md) section 3 hold
9. `cargo deny check`: licenses, advisories, duplicate versions and crate sources

Each gate lands with the code it checks. Today's `xtask/src/check.rs` runs all nine. Gate 6 checks both indexes, and gate 7 holds every protocol method to the `covers:` rule. Still to land: executing tutorials under `trycmd` in gate 5, the `covers:` rule for CLI commands in gate 7, and end-to-end browser tests for console screens in gate 2. A test in `xtask/src/check/tests.rs` pins the order and each gate's command.

There's no CI yet: no `.github/` workflow exists. When it lands, it runs the same command on all six release targets, plus `cargo mutants` on changed files and a short fuzzing pass on every target.

## Keywords

testing standard, tests, coverage, behavior coverage, test first, mutation testing, cargo mutants, line coverage, llvm-cov, unit tests, integration tests, conformance tests, protocol tests, proptest, property tests, fuzzing, cargo fuzz, end-to-end, assert_cmd, trycmd, tutorials, testkit, fixtures, readers, connected_daemon, connected_daemon_through, add_through, hung_up, listing_held, call_held, call_dropped, hold_tool_calls, hold_tool_listings, wait limit, content block, calls_then_answers, refusal_with_message, instructions_of, conversed, tools_offered, results_sent, assert_says_what_to_do_next, fake provider, fake site, fake MCP server, controlled clock, test-support, test-daemon, markedIn, structuredClone, cardElement, cardOf, groupOf, press, pressFocused, specsSent, playsSent, refusing, daemon fake, answer, settle, callsTo, resetDaemon, vi.mock, no sleep, ignore reason, xtask check, CI, python gate, cargo xtask python, fetched_python, target/python-wasi, offline tests
