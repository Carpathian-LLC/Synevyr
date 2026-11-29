#!/usr/bin/env python3
"""Stop hook. Reads the reply just written and records each rule of engagement it breaks.

The reply is already on screen when this runs, so blocking only repeats it. Violations are saved
and injected at the top of the next turn instead. The one exception: calling work done while it
is unverified or unreviewed stops the turn once, so the correction reaches the user now.
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rules  # noqa: E402
from _shared import (  # noqa: E402
    as_dict, as_text, blocks, read_payload, state_path, transcript_rows,
)
from review import unreviewed  # noqa: E402
from verification import unverified  # noqa: E402

# The maintainer skill's four ask-first cases, where ending on a question is allowed.
ASK_FIRST = re.compile(r"\b(scope|changelog|EAV|permission)\b", re.I)
FLATTERY = re.compile(r"\byou(?:'?re| are) (?:absolutely |totally |completely )?right\b", re.I)
TRAILING_OFFER = re.compile(
    r"\b(want me to|let me know|would you like|happy to|just say the word|shall i|"
    r"should i (go ahead|proceed)|anything else)\b", re.I,
)
PREAMBLE = re.compile(
    r"^\s*(you'?re (absolutely )?right|you are (absolutely )?right|great question|"
    r"good (question|catch|point)|absolutely|certainly|sure thing|of course|happy to)", re.I,
)
DONE_CLAIM = re.compile(
    r"\b(done|finished|complete[d]?|fixed|landed|all set|works now|"
    r"(ready|safe) to (push|commit|ship|merge|release))\b", re.I,
)
# Only the stated debt. A bare "unverified" also reads in a denial, such as "nothing is unverified".
HONEST_STATE = re.compile(r"\bnot (yet )?(verified|reviewed)\b", re.I)


def last_turn(rows):
    """The assistant text written since the last thing a human or a task notice said."""
    start = -1
    for i, row in enumerate(rows):
        if row.get("type") == "user" and not row.get("isMeta"):
            content = as_dict(row.get("message")).get("content")
            if isinstance(content, str) or any(b.get("type") == "text" for b in blocks(row)):
                start = i
    reply = []
    for row in rows[start + 1:]:
        if row.get("type") != "assistant":
            continue
        for block in blocks(row):
            text = as_text(block.get("text"))
            if block.get("type") == "text" and text.strip():
                reply.append(text)
    return "\n".join(reply)


def style_violations(reply):
    prose = re.sub(r"```.*?```", "", reply, flags=re.S)
    plain = rules.unquoted(prose)
    found = []
    if rules.EM_DASH in prose:
        found.append("Em dash. Banned in chat replies too.")
    if rules.EMOJI.search(prose):
        found.append("Emoji in a reply.")
    words = sorted({w.lower() for w in rules.BANNED.findall(plain)})
    if words:
        found.append(f"Banned words: {', '.join(words)}.")
    british = sorted({w.lower() for w in rules.BRITISH.findall(plain)})
    if british:
        found.append(f"British spelling: {', '.join(british[:5])}.")
    if FLATTERY.search(plain):
        found.append('Says "you\'re right". No flattery: check the facts and state them.')
    elif PREAMBLE.search(prose.strip()):
        found.append("Opens with agreement or preamble. Start with the finding.")
    tail = "\n".join([l for l in prose.strip().splitlines() if l.strip()][-3:])
    if not ASK_FIRST.search(tail):
        if TRAILING_OFFER.search(tail):
            found.append("Ends on a trailing offer. Stop after the work.")
        elif tail.rstrip().endswith("?"):
            found.append("Ends on a question outside the four ask-first cases. A decision that "
                         "is the user's goes through AskUserQuestion, with options scored.")
    return found


def done_violation(reply, transcript_path):
    claim = DONE_CLAIM.search(re.sub(r"```.*?```", "", reply, flags=re.S))
    if not claim or HONEST_STATE.search(reply):
        return None
    owed = unverified()
    pending = unreviewed(transcript_path)
    if not owed and not pending:
        return None
    parts = [
        f"{len(files)} {domain} file(s) no passing check has seen"
        for domain, files in owed.items()
    ]
    if pending:
        parts.append(f"{len(pending)} changed file(s) no reviewer has read")
    return (f'Said "{claim.group(0)}" while there are ' + " and ".join(parts) +
            ". That work is built, not verified or reviewed.")


def main():
    payload = read_payload(sys.stdin)
    transcript = as_text(payload.get("transcript_path"))
    reply = last_turn(transcript_rows(transcript))
    if not reply.strip():
        return 0
    found = style_violations(reply)
    done = done_violation(reply, transcript)
    if done:
        found.append(done)
        if not payload.get("stop_hook_active"):
            print(json.dumps({"decision": "block", "reason": (
                done + " Send one line now correcting the reply to say what is built and what "
                "is not yet verified or reviewed.")}))
    if found:
        lines = ["Your last reply broke rules of engagement:", ""]
        lines += [f"  - {item}" for item in found]
        lines += ["", "Do not answer that turn again or apologize. Apply these from now on."]
        state_path(payload.get("session_id"), "last_violations").write_text("\n".join(lines) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
