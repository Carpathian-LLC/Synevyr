# Indexes

These indexes list every public function and every protocol method in Synevyr, so you can find what exists before writing something new. They're generated from the source by `cargo xtask index` and never edited by hand. `cargo xtask check` fails when they're stale.

| Index | Lists | Generated from |
| --- | --- | --- |
| [functions.md](functions.md) | Every public function, by file, with the first paragraph of its doc comment | `crates/`, test code left out |
| [methods.md](methods.md) | Every JSON-RPC method and notification: direction, params, result, errors, the tutorial that covers it | `CATALOG` in `crates/protocol/src/methods.rs` and the tutorials' `covers:` lists |

After changing a public function, a protocol method or a tutorial's `covers:` list, run `cargo xtask index` and include the regenerated files in the same change.

## Keywords

indexes, function index, method index, endpoint index, protocol methods, JSON-RPC, generated, xtask index, search before writing, reuse
