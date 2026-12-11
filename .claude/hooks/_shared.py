#!/usr/bin/env python3
"""Helpers every Synevyr hook shares: payloads, session state, transcripts, git state, verdicts.

One copy of each helper, so a fix to how a payload or a transcript is read lands in every hook.
Standard library only, because a hook that needs an install is a hook that silently stops running.
"""
import functools
import hashlib
import json
import os
import pathlib
import re
import subprocess

HOOK_DIR = pathlib.Path(__file__).resolve().parent
WRITE_TOOLS = ("Write", "Edit", "MultiEdit", "NotebookEdit")

# Each domain is the code one check command verifies. A change in a domain is unverified until
# that command passes with the change on disk.
DOMAINS = {
    "platform": {
        "pattern": re.compile(
            r"^(crates|xtask|console|sdks|packs|\.cargo)/|^Cargo\.(toml|lock)$|"
            r"^(\.rustfmt|\.clippy|\.deny|rust-toolchain)\.toml$"
        ),
        "command": "cargo xtask check",
    },
    "hooks": {
        "pattern": re.compile(r"^\.claude/hooks/(?!\.state/).*\.py$"),
        "command": "python3 .claude/hooks/selftest.py",
    },
}

PALETTE_DOC = "Documentation/agent/design/palette.md"
APPROVED_LINE = re.compile(r"^Approved: \S", re.M)

# Commands that print a file's text. A line count prints none of it and a search prints only the
# lines that match, so wc, grep and rg are not here.
READ_COMMANDS = {"cat", "sed", "head", "tail", "less", "nl", "awk"}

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


def state_dir():
    # Tests point this elsewhere so they never read or clear a live session's debt.
    path = pathlib.Path(os.environ.get("SYNEVYR_HOOK_STATE") or HOOK_DIR / ".state")
    path.mkdir(parents=True, exist_ok=True)
    return path


def read_payload(stdin):
    try:
        data = json.load(stdin)
    except (ValueError, OSError):
        return {}
    return data if isinstance(data, dict) else {}


def state_path(session_id, name):
    sid = re.sub(r"[^A-Za-z0-9_-]", "", as_text(session_id) or "nosession")[:64]
    return state_dir() / f"{sid}.{name}"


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


# What the hooks read from a transcript. Tool output, thinking and Claude Code's bookkeeping rows
# are most of a long session's bytes and no hook reads them.
KEPT_ROWS = ("user", "assistant")
KEPT_ROW_KEYS = ("type", "timestamp", "isMeta", "isCompactSummary", "origin")
KEPT_BLOCKS = ("text", "tool_use", "tool_result")
KEPT_BLOCK_KEYS = ("type", "text", "id", "name", "input", "tool_use_id", "is_error")
# Bytes compared before a cached read is trusted: the file's start, and the bytes just before
# where the last read stopped. A rewritten transcript differs in one of them.
CHECKED_BYTES = 4096


def _slim(row):
    out = {key: row[key] for key in KEPT_ROW_KEYS if key in row}
    content = as_dict(row.get("message")).get("content")
    if isinstance(content, list):
        content = [{key: b[key] for key in KEPT_BLOCK_KEYS if key in b} for b in content
                   if isinstance(b, dict) and b.get("type") in KEPT_BLOCKS]
    out["message"] = {"content": content}
    return out


def _parse_rows(data):
    rows = []
    # A line may end halfway through a character, so a cut character must not crash the hook.
    for line in data.decode("utf-8", errors="replace").splitlines():
        try:
            row = json.loads(line) if line.strip() else None
        except ValueError:
            continue
        if isinstance(row, dict) and row.get("type") in KEPT_ROWS:
            rows.append(_slim(row))
    return rows


def _fingerprint(fh, offset):
    fh.seek(0)
    head = fh.read(min(offset, CHECKED_BYTES))
    tail_start = max(0, offset - CHECKED_BYTES)
    fh.seek(tail_start)
    tail = fh.read(offset - tail_start)
    return hashlib.sha256(head + b"\0" + tail).hexdigest()


def transcript_rows(path):
    """The user and assistant rows of a transcript, cut to the fields the hooks read. Only bytes
    added since the last read are parsed; the rest comes from a cache in the hook state folder,
    so a long session doesn't slow every hook call."""
    try:
        name = hashlib.sha256(os.path.abspath(path).encode()).hexdigest()[:32]
        cache_file = state_dir() / "transcripts" / f"{name}.json"
        cached = as_dict(load_json(cache_file, {}))
        offset, rows = cached.get("offset"), cached.get("rows")
        with open(path, "rb") as fh:
            size = fh.seek(0, os.SEEK_END)
            if (not isinstance(offset, int) or not isinstance(rows, list) or offset > size
                    or _fingerprint(fh, offset) != cached.get("fingerprint")):
                offset, rows = 0, []
            fh.seek(offset)
            data = fh.read()
            whole = data.rfind(b"\n") + 1
            rows += _parse_rows(data[:whole])
            fingerprint = _fingerprint(fh, offset + whole)
    except (OSError, TypeError, ValueError):
        return []
    if whole:
        _save_cache(cache_file, {"offset": offset + whole, "fingerprint": fingerprint,
                                 "rows": rows})
    return rows + _parse_rows(data[whole:])


def _save_cache(cache_file, data):
    # Hooks run side by side, so another one must never read half a cache.
    try:
        cache_file.parent.mkdir(parents=True, exist_ok=True)
        tmp = cache_file.with_name(f"{cache_file.name}.{os.getpid()}.tmp")
        tmp.write_text(json.dumps(data, separators=(",", ":")))
        os.replace(tmp, cache_file)
    except OSError:
        pass


def blocks(row):
    """The content blocks of a transcript row that are dicts, whatever shape the row has."""
    content = as_dict(row.get("message")).get("content")
    return [b for b in content if isinstance(b, dict)] if isinstance(content, list) else []


def own_rows(payload):
    """The rows of the one agent whose call fired the hook. Its context holds only the skills and
    standards it loaded itself, so a subagent never inherits what the main thread read."""
    path = as_text(payload.get("transcript_path"))
    agent = re.sub(r"[^A-Za-z0-9_-]", "", as_text(payload.get("agent_id")))
    if path and agent:
        path = str(pathlib.Path(path).with_suffix("") / "subagents" / f"agent-{agent}.jsonl")
    return transcript_rows(path)


def session_rows(path):
    """The main transcript plus every subagent transcript of the same session, because a
    subagent's hook payload names the main transcript while its own calls land in its own file."""
    rows = transcript_rows(path)
    if path:
        sub_dir = pathlib.Path(path).with_suffix("") / "subagents"
        if sub_dir.is_dir():
            for sub in sorted(sub_dir.glob("agent-*.jsonl")):
                rows += transcript_rows(str(sub))
    return rows


def _failed_ids(rows):
    return {b.get("tool_use_id") for row in rows for b in blocks(row)
            if b.get("type") == "tool_result" and b.get("is_error")}


def tool_calls(rows, succeeded_only=False):
    """Every tool_use in the rows as (name, input dict), optionally without errored ones."""
    failed = _failed_ids(rows) if succeeded_only else set()
    out = []
    for row in rows:
        if row.get("type") != "assistant":
            continue
        for block in blocks(row):
            if block.get("type") == "tool_use" and block.get("id") not in failed:
                out.append((as_text(block.get("name")), as_dict(block.get("input"))))
    return out


def skills_invoked(calls):
    """Skills whose rules are in context: loaded through the Skill tool, or their SKILL.md read in
    full, which puts the same text in front of the model when the skill list predates the skill."""
    names = set()
    for name, inp in calls:
        if name == "Skill":
            skill = (as_text(inp.get("skill")) or as_text(inp.get("name"))).strip().lower()
            if skill:
                names.add(skill.split(":")[-1])
        elif name == "Read" and not inp.get("offset") and not inp.get("limit"):
            path = as_text(inp.get("file_path"))
            found = re.search(r"\.claude/skills/([\w-]+)/SKILL\.md$", path)
            # Another repo's skill of the same name carries other rules.
            if found and full_path(path) == full_path(found.group(0)):
                names.add(found.group(1))
    return names


def command_words(command):
    """The words of each command a shell line chains, pipes or puts on its own line."""
    return [words for words in (s.split() for s in re.split(r"&&|\|\||;|\||\n", command)) if words]


def shell_reads(words):
    """The arguments of a command that prints the text of the files it names."""
    return words[1:] if words[0] in READ_COMMANDS else []


def full_path(path):
    return os.path.normpath(os.path.join(project_dir(), path.strip("'\"")))


def paths_read(calls):
    """Absolute paths of every file the calls showed the text of: a Read, or a cat or sed -n."""
    seen = set()
    for name, inp in calls:
        if name == "Read":
            seen.add(as_text(inp.get("file_path")))
        elif name == "Bash":
            for words in command_words(as_text(inp.get("command"))):
                seen.update(shell_reads(words))
    return {full_path(p) for p in seen if p}


def user_texts(rows):
    """What the human typed, oldest first, with system reminders and tool results removed."""
    out = []
    for row in rows:
        # A compaction summary is a user row the model wrote, and it quotes the user's words.
        if row.get("type") != "user" or row.get("isMeta") or row.get("isCompactSummary"):
            continue
        if as_dict(row.get("origin")).get("kind") not in (None, "human"):
            continue
        content = as_dict(row.get("message")).get("content")
        if isinstance(content, str):
            text = content
        elif isinstance(content, list):
            text = "\n".join(as_text(b.get("text")) for b in blocks(row) if b.get("type") == "text")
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


def file_digest(path):
    try:
        return hashlib.sha256(pathlib.Path(project_dir(), path).read_bytes()).hexdigest()
    except OSError:
        return "deleted"


def palette_approved():
    try:
        return bool(APPROVED_LINE.search(pathlib.Path(project_dir(), PALETTE_DOC).read_text()))
    except OSError:
        return False


def domain_of(path):
    for name, domain in DOMAINS.items():
        if domain["pattern"].search(path):
            return name
    return None


def load_json(path, empty):
    try:
        return json.loads(pathlib.Path(path).read_text())
    except (OSError, ValueError):
        return empty


def save_json(path, data):
    pathlib.Path(path).write_text(json.dumps(data, indent=1, sort_keys=True))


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


def advise(event, text):
    """Context added for the model without blocking anything."""
    print(json.dumps({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}}))
    return 0
