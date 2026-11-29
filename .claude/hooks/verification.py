#!/usr/bin/env python3
"""Which changed files a passing check has verified, read off the working tree.

As a PostToolUse hook on Bash: when a domain's check command succeeds, every changed file in that
domain is stamped at its current content. PostToolUse fires only for a command that exited 0,
and only the exact check command counts. As a library: unverified() lists changed files whose
content no passing check has seen, which the turn injection and the reply check report.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import (  # noqa: E402
    DOMAINS, as_dict, as_text, changed_paths, domain_of, file_digest, load_json, read_payload,
    save_json, state_dir,
)

STAMPS = "verification.json"


def _stamps_path():
    return state_dir() / STAMPS


def domain_for_command(command):
    """The domain a command verifies, or None. Only the exact command counts: an argument would
    narrow what ran, and a pipe or separator would hide its exit status."""
    command = command.strip()
    for name, domain in DOMAINS.items():
        if command == domain["command"]:
            return name
    return None


def stamp(domain):
    stamps = load_json(_stamps_path(), {})
    for path in changed_paths():
        if domain_of(path) == domain:
            stamps[path] = file_digest(path)
    save_json(_stamps_path(), stamps)


def unverified():
    """{domain: [paths]} of changed files whose current content no passing check has seen."""
    stamps = load_json(_stamps_path(), {})
    owed = {}
    for path in changed_paths():
        domain = domain_of(path)
        if domain and stamps.get(path) != file_digest(path):
            owed.setdefault(domain, []).append(path)
    return owed


def main():
    payload = read_payload(sys.stdin)
    tool_input = as_dict(payload.get("tool_input"))
    # A background command reports success when it starts, before the check has run.
    if payload.get("tool_name") != "Bash" or tool_input.get("run_in_background"):
        return 0
    domain = domain_for_command(as_text(tool_input.get("command")))
    if domain:
        stamp(domain)
    return 0


if __name__ == "__main__":
    sys.exit(main())
