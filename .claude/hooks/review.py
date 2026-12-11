#!/usr/bin/env python3
"""Review gate. Changed code counts as reviewed only once a finished `reviewer` agent has read
it, and only for as long as it stays as the reviewer left it.

A builder writes the code and the tests that check it, so its tests check what it believed.
Whether work is reviewed is therefore read off the working tree and the reviewer transcripts,
never off what any agent says about itself.

As a library: unreviewed() lists changed code this session wrote that no review covers. As a
PreToolUse hook on Agent: a reviewer launches only with the independent-review skill loaded and a
brief that carries no builder's verdict.
"""
import datetime
import os
import pathlib
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import (  # noqa: E402
    WRITE_TOOLS, as_dict, as_text, blocks, changed_paths, command_words, deny, domain_of,
    file_digest, git, load_json, own_rows, project_dir, read_payload, rel, save_json,
    session_rows, shell_reads, skills_invoked, state_dir, tool_calls, transcript_rows,
)

REVIEWER = "reviewer"
REVIEW_PREFIX = "Review:"
SKILL = "independent-review"
STAMPS = "review.json"
# Options that make git diff print names, counts or nothing instead of the patch. One that takes
# a value, such as --stat=200, is matched by its name.
LISTING_FLAGS = {"--stat", "--name-only", "--name-status", "--shortstat", "--numstat", "--dirstat",
                 "--summary", "--compact-summary", "--raw", "--quiet", "--no-patch", "-s"}
SLACK_SECONDS = 2
# A verdict the reviewer would anchor on instead of reading the code.
VERDICT = re.compile(
    r"\b\d+\s+(tests?\s+)?pass(ed|ing)?\b|\btests\s+(all\s+)?pass(ed|ing)?\b|"
    r"\b(the|an|another|earlier|previous|other)\s+agent\s+"
    r"(fixed|verified|confirmed|checked|tested)\b|"
    r"\b(already|has been)\s+(verified|tested|reviewed)\b",
    re.I,
)


def _when(stamp):
    try:
        return datetime.datetime.fromisoformat(str(stamp).replace("Z", "+00:00")).timestamp()
    except ValueError:
        return 0.0


def _timed_calls(rows):
    """(time the call's result came back, tool name, input) for each call in the rows."""
    done_at, failed = {}, set()
    for row in rows:
        for block in blocks(row):
            if block.get("type") == "tool_result":
                done_at[block.get("tool_use_id")] = _when(row.get("timestamp"))
                if block.get("is_error"):
                    failed.add(block.get("tool_use_id"))
    calls = []
    for row in rows:
        if row.get("type") != "assistant":
            continue
        for block in blocks(row):
            if block.get("type") == "tool_use" and block.get("id") not in failed:
                when = done_at.get(block.get("id")) or _when(row.get("timestamp"))
                calls.append((when, as_text(block.get("name")), as_dict(block.get("input"))))
    return calls


def _git_verb(words):
    """Index of a git command's subcommand, past the global options, or 0 if it is not git."""
    if words[0] != "git":
        return 0
    at = 1
    while at < len(words) and words[at].startswith("-"):
        at += 2 if words[at] in ("-C", "-c") else 1
    return at if at < len(words) else 0


def evidence(rows):
    """({file: when last read}, {file or folder: when last diffed}). A read names one file, since
    a search over a folder is not a read of every file in it. A bare `git diff` names nothing."""
    reads, diffs = {}, {}

    def note(seen, name, when):
        name = name.strip("'\"").rstrip("/")
        if name and not name.startswith("-"):
            seen[name] = max(seen.get(name, 0.0), when)

    for when, name, inp in _timed_calls(rows):
        if name in ("Read",) + WRITE_TOOLS:
            note(reads, as_text(inp.get("file_path")) or as_text(inp.get("notebook_path")), when)
        elif name == "Bash":
            for words in command_words(as_text(inp.get("command"))):
                verb = _git_verb(words)
                options = {word.split("=", 1)[0] for word in words[verb + 1:]}
                # git show and git log print commits, never the uncommitted change under review.
                if verb and words[verb] == "diff" and not LISTING_FLAGS & options:
                    for word in words[verb + 1:]:
                        if word not in ("HEAD", "--"):
                            note(diffs, word, when)
                for word in shell_reads(words):
                    note(reads, word, when)
    return reads, diffs


def _read_at(path, reads, diffs, untracked):
    full = os.path.join(project_dir(), path)
    times = [t for name, t in reads.items() if name in (path, full)]
    # git diff never prints an untracked file, so naming one, or its folder, shows nothing.
    if path not in untracked:
        times += [t for name, t in diffs.items() if name in (path, full)
                  or path.startswith(name + "/") or full.startswith(name + "/")]
    return max(times, default=0.0)


def refresh(transcript_path, state):
    """Stamp each changed file a finished reviewer read after its last change. A transcript is
    read again whenever its size changes, so a reviewer resumed for a second pass gets its reads
    counted."""
    if not transcript_path:
        return
    for meta_path in pathlib.Path(transcript_path).parent.glob("*/subagents/agent-*.meta.json"):
        meta = as_dict(load_json(meta_path, {}))
        described = str(meta.get("description", "")).startswith(REVIEW_PREFIX)
        if meta.get("agentType") != REVIEWER and not described:
            continue
        if not meta.get("finished"):
            continue
        log = meta_path.with_name(meta_path.name.replace(".meta.json", ".jsonl"))
        try:
            size = log.stat().st_size
        except OSError:
            size = 0
        if state["processed"].get(meta_path.name) == size:
            continue
        reads, diffs = evidence(transcript_rows(str(log)))
        untracked = set(git("ls-files", "--others", "--exclude-standard", "-z").split("\0"))
        for path in changed_paths():
            if not domain_of(path):
                continue
            try:
                touched = os.path.getmtime(os.path.join(project_dir(), path))
            except OSError:
                touched = 0.0
            read_at = _read_at(path, reads, diffs, untracked)
            if read_at and touched <= read_at + SLACK_SECONDS:
                state["stamps"][path] = file_digest(path)
        state["processed"][meta_path.name] = size


def session_edits(transcript_path):
    """Repo-relative paths every agent of this session wrote with an edit tool."""
    out = set()
    for name, inp in tool_calls(session_rows(transcript_path)):
        target = as_text(inp.get("file_path")) or as_text(inp.get("notebook_path"))
        path = rel(target) if name in WRITE_TOOLS and target else ""
        if path and not os.path.isabs(path):
            out.add(path)
    return out


def unreviewed(transcript_path):
    """Changed code this session's agents wrote whose current content no reviewer has read."""
    transcript_path = as_text(transcript_path)
    path = state_dir() / STAMPS
    state = load_json(path, {"stamps": {}, "processed": {}})
    refresh(transcript_path, state)
    save_json(path, state)
    mine = session_edits(transcript_path)
    return sorted(p for p in changed_paths()
                  if p in mine and domain_of(p) and state["stamps"].get(p) != file_digest(p))


def launch_refusal(inp, calls):
    as_reviewer = inp.get("subagent_type") == REVIEWER
    prompt = as_text(inp.get("prompt"))
    if not as_reviewer and not as_text(inp.get("description")).startswith(REVIEW_PREFIX):
        return None
    if SKILL not in skills_invoked(calls):
        return (f"Load the `{SKILL}` skill before launching a reviewer. It says what the brief "
                f"carries and what it must leave out.")
    if not as_reviewer and "reviewer.md" not in prompt:
        return ("A review launched as a general agent must be told to read and follow "
                ".claude/agents/reviewer.md.")
    hit = VERDICT.search(prompt)
    if hit:
        return (f'The reviewer brief carries a verdict ("{hit.group(0)}"). A reviewer handed a '
                f"conclusion confirms it. Give the files, the diff scope and the user's request "
                f"in the user's words, and leave out what any agent claimed or tested.")
    return None


def main():
    payload = read_payload(sys.stdin)
    if payload.get("tool_name") != "Agent":
        return 0
    # The launcher's own context must hold the skill, so only its own calls count.
    calls = tool_calls(own_rows(payload), succeeded_only=True)
    reason = launch_refusal(as_dict(payload.get("tool_input")), calls)
    return deny(reason) if reason else 0


if __name__ == "__main__":
    sys.exit(main())
