#!/usr/bin/env python3
"""UserPromptSubmit. What it prints lands at the freshest point of context on every turn, where
rules are followed, instead of decaying at the top of a long session.

In falling order of urgency: the verdict on the last reply, unverified changes, unreviewed
changes, then the hard rules.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import DOMAINS, HOOK_DIR, read_payload, state_path  # noqa: E402
from review import unreviewed  # noqa: E402
from verification import unverified  # noqa: E402

HARD_RULES = HOOK_DIR / "hard_rules.md"
SHOWN = 10


def listed(paths):
    more = f"\n  and {len(paths) - SHOWN} more" if len(paths) > SHOWN else ""
    return "\n  ".join(paths[:SHOWN]) + more


def main():
    payload = read_payload(sys.stdin)
    out = []
    last = state_path(payload.get("session_id"), "last_violations")
    if last.exists():
        out.append(last.read_text().rstrip())
        last.unlink(missing_ok=True)

    for domain, paths in unverified().items():
        out.append(f"VERIFICATION DEBT ({domain}): {len(paths)} changed file(s) no passing "
                   f"`{DOMAINS[domain]['command']}` has seen at their current content. Never "
                   f"call this work done until it passes:\n  {listed(paths)}")

    pending = unreviewed(payload.get("transcript_path"))
    if pending:
        out.append(f"REVIEW DEBT: {len(pending)} changed file(s) this session wrote have no "
                   f"reviewer read since their last change. Built, not reviewed:\n"
                   f"  {listed(pending)}")

    if HARD_RULES.exists():
        out.append(HARD_RULES.read_text().rstrip())
    print("\n\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
