# Synevyr repository layout

This is the shape of the repository and the rules for which code may depend on which. The edit hook refuses a file outside this layout, and `cargo xtask check` refuses a crate dependency that breaks the rules below. A new top-level folder or root file is the user's decision; once approved, it's added here and to `guard_edit.py` in the same change.

## 1. Top level

```text
Synevyr/
├── Cargo.toml               Rust workspace, shared lints and dependencies
├── crates/                  every Rust library and binary
├── xtask/                   the repo's own tooling: check, console, index, docs
├── console/                 the console in SolidJS and TypeScript, shown in the desktop app
├── sdks/                    TypeScript, Python and Go SDKs, generated from the protocol
├── packs/                   first-party tool packs (general)
├── Documentation/           agent/ and user/ documentation
├── .cargo/                  the alias that makes `cargo xtask` run the xtask crate
├── .claude/                 hooks, skills and agents that enforce these standards
└── .github/                 CI workflows
```

Root files allowed: `README.md`, `CLAUDE.md`, `LICENSE.md`, `Cargo.toml`, `Cargo.lock` and `rust-toolchain.toml`, which cargo and rustup only read at the root, and the hidden tool settings `.rustfmt.toml`, `.clippy.toml`, `.deny.toml`, `.editorconfig`, `.gitignore` and `.gitattributes`. Nothing else lives at the root.

## 2. Crates

| Crate | Folder | Holds |
| --- | --- | --- |
| `synevyr-protocol` | `crates/protocol` | JSON-RPC message types, method list, version negotiation |
| `synevyr-client` | `crates/client` | Connecting to the daemon: socket discovery, auth, streaming, cancellation |
| `synevyr-daemon` | `crates/daemon` | Router, policy, credentials, audit, plugin supervision |
| `synevyr-plugin-host` | `crates/plugin-host` | The sandboxed WASM runner the daemon spawns |
| `synevyr-sandbox` | `crates/sandbox` | Running code a model wrote as WebAssembly under wasmtime, the Python runtime it runs on, and the confined folders it may touch |
| `synevyr-plugin-sdk` | `crates/plugin-sdk` | What tool authors build against |
| `synevyr-cli` | `crates/cli` | The `synevyr` binary: runs the daemon and the CLI commands, and starts the agent as its own process for `synevyr agent` |
| `synevyr-agent` | `crates/agent` | The `synevyr-agent` binary: the Synevyr agent, shipped and released with the core |
| `synevyr-app` | `crates/app` | The desktop app: the console in a Tauri window, with commands that reach the daemon through `client` |
| `synevyr-testkit` | `crates/testkit` | Test fixtures, used only as a dev-dependency |

## 3. Dependency rules

```text
protocol      depends on nothing in the workspace
client        protocol
daemon        protocol, plugin-sdk, sandbox
plugin-host   protocol, plugin-sdk, sandbox
plugin-sdk    protocol
sandbox       protocol
cli           protocol, client, daemon
app           protocol, client, daemon       daemon only to start one when none runs
agent         protocol, client               never daemon, never plugin-host
testkit       anything, as a dev-dependency only
xtask         protocol, to generate the method index from the method list
```

`cli` starts the agent by running its binary, not by linking it, so no crate depends on `agent`.

The harness reaches the daemon only through `client`, which sends messages over the socket. It can't import daemon code, so it can't call the policy engine directly or reach the credential store. That's the boundary [architecture.md](../design/architecture.md) relies on, and the build enforces it.

## 4. Inside a crate

```text
crates/<area>/
  Cargo.toml                 inherits workspace lints and dependencies
  src/
    lib.rs or main.rs        module declarations and the public surface only
    error.rs                 the crate's one error enum
    <module>.rs              one responsibility, under 400 lines
    <module>/                the children of <module>.rs, once it grows any
      tests.rs               that module's unit tests
  tests/                     integration tests against the public API
  fuzz/                      fuzz targets, when the crate parses untrusted input
```

No `utils`, `helpers`, `common` or `misc` modules. Shared code goes in the lowest crate both callers depend on.

## 5. Outside this repository

The security pack lives in its own private repository and builds against the published `plugin-sdk` and pack format, as any outside author would.

## Keywords

repository layout, folders, top level, root files, crates, workspace, dependency rules, crate boundaries, harness boundary, protocol, client, daemon, plugin host, plugin sdk, sandbox, cli, app, desktop app, Tauri, agent, testkit, module layout, tests.rs, fuzz, security pack, private repo
