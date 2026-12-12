#!/usr/bin/env python3
"""SessionStart. States the branch, the uncommitted files, the Rust toolchain and the palette
gate, so the session starts knowing them without spending a tool call."""
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import changed_paths, git, palette_approved, read_payload  # noqa: E402

SHOWN = 6
RUSTUP_CARGO = os.path.expanduser("~/.cargo/bin/cargo")


def toolchain_line():
    if shutil.which("cargo"):
        return f"  Rust toolchain: {shutil.which('cargo')}."
    if os.path.exists(RUSTUP_CARGO):
        return ("  Rust toolchain: installed in ~/.cargo/bin but not on PATH, so `cargo xtask "
                "check` cannot run. Tell the user to add `. \"$HOME/.cargo/env\"` to their shell "
                "profile and restart the session.")
    return ("  Rust toolchain: not installed. `cargo xtask check` cannot run, so platform code "
            "cannot be verified. Say so before writing any Rust.")


def palette_line():
    if palette_approved():
        return "  Palette: approved. Console work is open."
    return ("  Palette: not approved. Console work is closed until the user picks one from "
            "an artifact.")


def main():
    read_payload(sys.stdin)
    branch = git("rev-parse", "--abbrev-ref", "HEAD").strip()
    dirty = changed_paths()
    lines = ["Session check:"]
    if branch:
        lines.append(f"  Branch: {branch}")
    if dirty:
        more = f" and {len(dirty) - SHOWN} more" if len(dirty) > SHOWN else ""
        lines.append(f"  {len(dirty)} uncommitted file(s): {', '.join(dirty[:SHOWN])}{more}.")
    else:
        lines.append("  Working tree clean.")
    lines += [toolchain_line(), palette_line()]
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
