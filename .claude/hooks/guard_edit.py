#!/usr/bin/env python3
"""PreToolUse on file writes. Refuses an edit the rules of engagement say cannot happen yet.

Five gates, in order: the file sits inside the repository layout; plans never land on disk; the
console stays closed until the user has approved a palette, and only the user can approve one;
the maintainer skill and the area skill are loaded and the area's standard read, by the agent
making the edit. Anything under .claude/ is exempt from the last two so the harness itself stays
editable, except the hooks' own state, which no tool writes.
"""
import os
import pathlib
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import (  # noqa: E402
    APPROVED_LINE, PALETTE_DOC, RUST_TEST, WRITE_TOOLS, as_dict, as_text, deny, edit_text,
    full_path, own_rows, palette_approved, paths_read, project_dir, read_payload, rel,
    skills_invoked, tool_calls, transcript_rows, user_texts,
)

STANDARDS = "Documentation/agent/standards"
LAYOUT_DOC = f"{STANDARDS}/repository-layout.md"
MAINTAINER = "maintainer"
HOOK_STATE = ".claude/hooks/.state/"

TOP_FOLDERS = {
    "crates", "xtask", "console", "sdks", "packs", "Documentation", ".cargo", ".claude", ".github",
}
ROOT_FILES = {
    "README.md", "CLAUDE.md", "LICENSE.md", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
    ".rustfmt.toml", ".clippy.toml", ".deny.toml", ".editorconfig", ".gitignore", ".gitattributes",
}

RUST = re.compile(r"\.rs$|(^|/)Cargo\.toml$|^(\.rustfmt|\.clippy|\.deny|rust-toolchain)\.toml$")
TEST_CONTENT = re.compile(r"#\[(tokio::)?test\b|#\[cfg\(test\)\]|proptest!")

# (applies to (path, new text), skills to load, standards to have read). Every match applies.
AREAS = [
    (lambda p, t: bool(RUST.search(p)), ["rust-code"], [f"{STANDARDS}/coding.md"]),
    (lambda p, t: p.startswith("crates/protocol/"), ["protocol-change"], []),
    (lambda p, t: bool(RUST_TEST.search(p)) or (p.endswith(".rs") and bool(TEST_CONTENT.search(t))),
     ["testing"], [f"{STANDARDS}/testing.md"]),
    (lambda p, t: p.startswith("console/"), ["console"], []),
    (lambda p, t: p.endswith(".md"), ["docs-and-tutorials"],
     [f"{STANDARDS}/documentation.md", f"{STANDARDS}/tone-and-copy.md"]),
]

PLAN_NAME = re.compile(
    r"(plan|proposal|summary|analysis|notes?|todo|implementation|refactor|audit|review|"
    r"findings|handoff|next[_-]?steps)", re.I,
)
APPROVAL_WORDS = re.compile(
    r"\b(approve[ds]?|lock (it|this|that) in|go with|ship (it|this|that)|use (this|that|option))\b",
    re.I,
)
SHARED_OPTION_WORDS = {"approved", "option", "palette", "color", "colors", "carpathian", "synevyr"}
# Misspellings included: the user approved with "color pallete".
ABOUT_PALETTE = re.compile(r"colou?rs?|pal+et+e?s?", re.I)


def layout_refusal(path):
    if path.startswith(HOOK_STATE):
        return ("That is hook state: the verification and review stamps only the hooks write. "
                "Run the check command, or get a reviewer to read the file, instead.")
    top = path.split("/", 1)[0]
    if "/" in path and top in TOP_FOLDERS or path in ROOT_FILES:
        return None
    return (f"{path} is outside the repository layout in {LAYOUT_DOC}. A new top-level folder "
            f"or root file is the user's decision: ask, then add it to the layout doc and to "
            f"guard_edit.py in the same change.")


def plan_refusal(path, tool):
    if (tool == "Write" and path.endswith(".md")
            and not path.startswith(("Documentation/", ".claude/"))
            and not os.path.exists(os.path.join(project_dir(), path))
            and PLAN_NAME.search(os.path.basename(path))):
        return (f"Plans, proposals and summaries go inline in chat, never to a file. Do not "
                f"create {path}. Put the plan in your reply.")
    return None


def user_chose(approved_line, said):
    """The user's message names the option the Approved line records, as "option B" or by a word
    of its name ("Teal palette"), and either approves in words or is about the palette."""
    choice = approved_line.split(":", 1)[-1].split(",")[0]
    names = set(re.findall(r"[a-z]{4,}", choice.lower())) - SHARED_OPTION_WORDS
    letter = re.search(r"\b([A-Z])\b", choice)
    named = bool(names & set(re.findall(r"[a-z]{4,}", said.lower()))) or bool(
        letter and re.search(rf"\boption\s+{letter.group(1)}\b", said, re.I))
    return named and bool(APPROVAL_WORDS.search(said) or ABOUT_PALETTE.search(said))


def file_after(tool, tool_input, current):
    """The whole file as the write leaves it. An edit can rewrite half a line, so only the
    finished text shows which Approved: line the file ends up with."""
    if tool == "Write":
        return as_text(tool_input.get("content"))
    edits = tool_input.get("edits") if tool == "MultiEdit" else [tool_input]
    for edit in edits if isinstance(edits, list) else []:
        edit = as_dict(edit)
        old, new = as_text(edit.get("old_string")), as_text(edit.get("new_string"))
        # An empty old_string creates the file, and replacing "" puts the new text in.
        current = current.replace(old, new, -1 if edit.get("replace_all") else 1)
    return current


def approvals_added(tool, tool_input):
    """Approved: lines the palette doc holds after the write and did not hold before it."""
    try:
        current = pathlib.Path(project_dir(), PALETTE_DOC).read_text()
    except OSError:
        current = ""
    before = current.splitlines()
    return [line for line in file_after(tool, tool_input, current).splitlines()
            if APPROVED_LINE.match(line) and line not in before]


def palette_refusal(path, tool, tool_input, rows):
    # A case variant of a missing palette doc is the file palette_approved() opens on a
    # case-insensitive disk.
    added = approvals_added(tool, tool_input) if path.lower() == PALETTE_DOC.lower() else []
    if added:
        said = user_texts(rows)
        if not said or not user_chose(added[0], said[-1]):
            return ("Only the user approves the palette. Their last message did not approve "
                    "one, so do not write the Approved: line. Show them the palette artifact "
                    "and wait for their decision.")
    if path.startswith("console/") and not palette_approved():
        return (f"No console work until the user approves a palette. {PALETTE_DOC} has no "
                f"Approved: line. Publish palette options as an artifact, let the user "
                f"choose, then record the choice there.")
    return None


def area_refusal(path, new, calls):
    skills = skills_invoked(calls)
    read = paths_read(calls)
    needed_skills, needed_docs = [], []
    for applies, area_skills, docs in AREAS:
        if applies(path, new):
            needed_skills += area_skills
            needed_docs += docs
    missing = [s for s in [MAINTAINER] + needed_skills if s not in skills]
    if missing:
        names = ", ".join(f"`{s}`" for s in missing)
        return (f"Load the {names} skill(s) before editing {path}. They carry the rules this "
                f"area is held to. This is not a judgment call.")
    # A standard that does not exist yet cannot be read, so the first draft of it is not gated.
    unread = [d for d in needed_docs if full_path(d) not in read
              and os.path.exists(full_path(d))]
    if unread:
        return (f"Read {', '.join(unread)} before editing {path}. The standard is the contract "
                f"for this area; update it in the same change if this edit makes it wrong.")
    return None


def main():
    payload = read_payload(sys.stdin)
    tool = payload.get("tool_name")
    if tool not in WRITE_TOOLS:
        return 0
    tool_input = as_dict(payload.get("tool_input"))
    path = rel(as_text(tool_input.get("file_path")) or as_text(tool_input.get("notebook_path")))
    if not path or os.path.isabs(path):
        return 0
    new = edit_text(tool, tool_input)
    # The user's messages are in the main transcript, even when a subagent makes the edit.
    user_rows = transcript_rows(as_text(payload.get("transcript_path")))

    refusal = (layout_refusal(path) or plan_refusal(path, tool)
               or palette_refusal(path, tool, tool_input, user_rows))
    if not refusal and not path.startswith(".claude/"):
        refusal = area_refusal(path, new, tool_calls(own_rows(payload), succeeded_only=True))
    return deny(refusal) if refusal else 0


if __name__ == "__main__":
    sys.exit(main())
