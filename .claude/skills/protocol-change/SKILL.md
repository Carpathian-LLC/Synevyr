---
name: protocol-change
description: Checklist for adding, changing or removing a Synevyr JSON-RPC method or message type. Load before editing crates/protocol, a daemon method handler, the client crate's method surface, or an SDK. Covers versioning, every layer a method touches, conformance tests, the method index and the tutorial.
---

# Protocol change

The protocol is the contract between the daemon and every harness, CLI and console. A change here reaches every client, so it lands in one change across every layer.

## Every method change touches

1. `crates/protocol`: the request, response, error and notification types. One definition; every other layer imports it.
2. `crates/daemon`: the handler, with policy evaluated in the daemon before anything runs.
3. `crates/client`: the typed call.
4. `crates/cli`: the command that exposes it, if users call it directly.
5. `sdks/`: regenerated from the protocol types, never hand-edited.
6. Conformance tests: success, each error variant, cancellation mid-flight, and progress for anything long.
7. `cargo xtask index` to regenerate the method index.
8. The user tutorial whose `covers:` list names the method, and the agent design doc if the surface changed.

## Versioning

- Adding a method or an optional field is a minor change.
- Removing or renaming a method, or changing a field's meaning, is a major change. The daemon keeps serving the previous major for one release cycle, as `architecture.md` section 4 requires.
- Until Synevyr's first release, a change to a field's meaning is a minor change, since every client lives in this repository and changes with the daemon. `architecture.md` section 4 names the changes made this way; add yours there. The first release ends the exception.
- `protocol.version` negotiation is tested for N and N-1 in every major change.

## Keywords

protocol, JSON-RPC, method, request, response, notification, error, versioning, protocol version, breaking change, daemon handler, client, SDK, conformance test, method index, tutorial, covers
