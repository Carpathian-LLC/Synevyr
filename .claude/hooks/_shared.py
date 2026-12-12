#!/usr/bin/env python3
"""Helpers every Synevyr hook shares: payloads, paths, the transcript, git state, verdicts.

One copy of each helper, so a fix to how a payload or a transcript is read lands in every hook.
Standard library only, because a hook that needs an install is a hook that silently stops running.
"""
import functools
import json
import os
import pathlib
import re
import subprocess

HOOK_DIR = pathlib.Path(__file__).resolve().parent
WRITE_TOOLS = ("Write", "Edit", "MultiEdit", "NotebookEdit")

PALETTE_DOC = "Documentation/agent/design/palette.md"
APPROVED_LINE = re.compile(r"^Approved: \S", re.M)

# Unit tests live in a module's tests.rs and integration tests under tests/, so a path decides.
RUST_TEST = re.compile(r"(^|/)(tests|benches|fuzz)/|(^|/)tests\.rs$|^crates/testkit/")


def as_text(value):
    """The value if it is a string, else empty. A payload field of an unexpected shape reads as
    absent, because a hook that crashes exits 1 and Claude Code then runs the tool ungated."""
    return value if isinstance(value, str) else ""


def as_dict(value):
    return value if isinstance(value, dict) else {}


def _new_strings(tool_input):
    edits = tool_input.get("edits")
    if not isinstance(edits, list):
        return ""
    return "\n".join(as_text(e.get("new_string")) for e in edits if isinstance(e, dict))


NEW_TEXT = {
    "Write": lambda i: as_text(i.get("content")),
    "Edit": lambda i: as_text(i.get("new_string")),
    "MultiEdit": _new_strings,
    "NotebookEdit": lambda i: as_text(i.get("new_source")),
}


def project_dir():
    return os.environ.get("CLAUDE_PROJECT_DIR") or str(HOOK_DIR.parent.parent)


def read_payload(stdin):
    try:
        data = json.load(stdin)
    except (ValueError, OSError):
        return {}
    return data if isinstance(data, dict) else {}


@functools.lru_cache(maxsize=None)
def _names(folder):
    # A session's edits name thousands of paths in the same few folders, and a hook runs for well
    # under a second, so each folder is listed once per run.
    try:
        return tuple(os.listdir(folder))
    except OSError:
        return ()


def on_disk_case(full):
    """The absolute path spelled as the filesystem spells it. On a case-insensitive disk
    `LIB.RS` opens `lib.rs`, so every rule keyed on a path must see the name that exists."""
    parts = pathlib.PurePath(full).parts
    out = parts[0] if parts else full
    for part in parts[1:]:
        target = os.path.join(out, part)
        if os.path.exists(target):
            names = _names(out) or (part,)
            if part not in names:
                part = next((n for n in names if n.lower() == part.lower()), part)
        out = os.path.join(out, part)
    return out


def rel(path):
    """Repo-relative path, or the absolute path when it lies outside the repo."""
    root = on_disk_case(os.path.realpath(project_dir()))
    full = on_disk_case(os.path.realpath(os.path.join(root, path))) if path else ""
    return os.path.relpath(full, root) if full.startswith(root + os.sep) else full


def edit_text(tool, tool_input):
    """The text a write-tool call puts into the file."""
    return NEW_TEXT[tool](tool_input) if tool in NEW_TEXT else ""


def _user_rows(path):
    """The user rows of a transcript. Read straight from the file and never cached, so only the
    rare hook decision that needs the user's own words pays for a long session."""
    try:
        with open(path, "rb") as fh:
            for line in fh:
                # Most of a long session's bytes are tool output and assistant rows.
                if b'"user"' not in line:
                    continue
                # A line may end halfway through a character, so a cut character must not crash.
                try:
                    row = json.loads(line.decode("utf-8", errors="replace"))
                except ValueError:
                    continue
                if isinstance(row, dict) and row.get("type") == "user":
                    yield row
    except (OSError, TypeError, ValueError):
        return


def user_texts(path):
    """What the human typed in a transcript, oldest first, with system reminders and tool results
    removed."""
    out = []
    for row in _user_rows(path):
        # A compaction summary is a user row the model wrote, and it quotes the user's words.
        if row.get("isMeta") or row.get("isCompactSummary"):
            continue
        if as_dict(row.get("origin")).get("kind") not in (None, "human"):
            continue
        content = as_dict(row.get("message")).get("content")
        if isinstance(content, str):
            text = content
        elif isinstance(content, list):
            text = "\n".join(as_text(b.get("text")) for b in content
                             if isinstance(b, dict) and b.get("type") == "text")
        else:
            continue
        text = re.sub(r"<system-reminder>.*?</system-reminder>", "", text, flags=re.S).strip()
        if text and "<task-notification>" not in text:
            out.append(text)
    return out


def git(*args):
    try:
        return subprocess.run(
            ["git", "-C", project_dir(), *args], capture_output=True, text=True, timeout=20
        ).stdout
    except (OSError, subprocess.SubprocessError):
        return ""


def changed_paths():
    """Repo-relative paths of every modified, added, deleted or untracked file."""
    out = []
    skip_next = False
    for entry in git("status", "--porcelain", "-z", "--untracked-files=all").split("\0"):
        if skip_next or len(entry) < 4:
            skip_next = False
            continue
        # A rename's second NUL-separated entry is its old name, which no longer exists.
        skip_next = entry[0] in "RC"
        out.append(entry[3:])
    return out


def palette_approved():
    try:
        return bool(APPROVED_LINE.search(pathlib.Path(project_dir(), PALETTE_DOC).read_text()))
    except OSError:
        return False


def deny(reason):
    """PreToolUse refusal. The reason is all the model is told, so it says what to do instead."""
    print(json.dumps({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    }))
    return 0
