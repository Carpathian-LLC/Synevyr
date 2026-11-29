#!/usr/bin/env python3
"""PostToolUse on file writes. Holds what a tool just wrote to the rules a machine can check.

Only the text the tool wrote is judged, never the rest of the file, so a file carrying an old
violation never blocks an unrelated edit. Exit 2 hands the report back to the model to fix now.
Whole-file rules (length, a doc's closing Keywords section) read the file as it now stands.
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rules  # noqa: E402
from _shared import (  # noqa: E402
    RUST_TEST, WRITE_TOOLS, advise, as_dict, as_text, edit_text, project_dir, read_payload, rel,
)

# One terminal-output module per binary that talks to a person: the CLI and the repo's tooling.
OUTPUT_MODULES = ("crates/cli/src/output.rs", "xtask/src/output.rs")
MAX_RUST_FILE_LINES = 400
CONSOLE = re.compile(r"^console/")
CONSOLE_CODE = re.compile(r"\.(ts|tsx|js|jsx|css|html|svg)$")
CONSOLE_TOKENS = "console/src/styles/tokens.css"
TUTORIAL = re.compile(r"^Documentation/user/tutorials/.+\.md$")
EXEMPT = re.compile(r"^\.claude/hooks/")
# Legal text is not documentation this repo writes.
NOT_DOCS = {"LICENSE.md"}
# Trait methods and entry points share names across types by design, so they never mean reuse.
COMMON_FN = {
    "new", "main", "default", "fmt", "from", "into", "try_from", "drop", "clone", "eq", "hash",
    "deref", "as_ref", "borrow", "next", "call", "run", "build", "handle", "parse", "serialize",
    "deserialize", "poll", "source", "description", "visit", "from_str", "cmp", "partial_cmp",
}

RUST_RULES = [
    (re.compile(r"\.unwrap\(\)"),
     "No unwrap() outside tests. Return a typed error from the crate's error module with ?."),
    (re.compile(r"\.expect\("),
     "No expect() outside tests. Return a typed error with ?."),
    (re.compile(r"\b(panic|todo|unimplemented|dbg)!\s*\("),
     "No panic!, todo!, unimplemented! or dbg! outside tests. Return an error or finish the code."),
    (re.compile(r"#!?\[allow\("),
     'Write #[expect(lint, reason = "why")] so the exception is stated and expires when unneeded.'),
    (re.compile(r"env::var(_os)?\([^)]*\)\s*\.\s*(unwrap_or|ok\(\)\s*\.\s*unwrap_or)"),
     "No fallback values for configuration. A missing variable is a hard failure."),
]
PRINT = (re.compile(r"\b(e?println|e?print)!\s*\("),
         f"Terminal output goes through {' or '.join(OUTPUT_MODULES)} only. Everything else "
         f"logs with tracing.")

CONSOLE_RULES = [
    (rules.GLASS, "No glassmorphism: no backdrop blur, frost or glass surfaces."),
    (rules.GRADIENT, "No gradients."),
    (re.compile(r"\bconsole\.\w+\("), "No console calls in console code."),
    (re.compile(r"eslint-disable"), "No eslint-disable. Fix the code."),
    (re.compile(r"^\s*(//|/\*(?!\*))"), "No comments in frontend code."),
]


def rust_violations(path, text):
    if RUST_TEST.search(path):
        return []
    found = [(rule, rules.line_hits(text, pattern)) for pattern, rule in RUST_RULES]
    if path not in OUTPUT_MODULES:
        found.append((PRINT[1], rules.line_hits(text, PRINT[0])))
    if re.search(r"\bunsafe\b", text) and "SAFETY:" not in text:
        found.append(("unsafe needs a // SAFETY: comment on the line above saying why it holds.",
                      rules.line_hits(text, re.compile(r"\bunsafe\b"))))
    return [(rule, hits) for rule, hits in found if hits]


def rust_file_violations(path):
    if RUST_TEST.search(path):
        return []
    try:
        count = sum(1 for _ in open(os.path.join(project_dir(), path)))
    except OSError:
        return []
    if count <= MAX_RUST_FILE_LINES:
        return []
    return [(f"{path} is {count} lines, over the {MAX_RUST_FILE_LINES}-line limit. Split it by "
             f"responsibility into sibling modules, and move tests into tests.rs.", [(0, "")])]


def console_violations(path, text):
    if not CONSOLE_CODE.search(path):
        return []
    found = [(rule, rules.line_hits(text, pattern)) for pattern, rule in CONSOLE_RULES]
    found.append(("No purple, anywhere, in any shade.", rules.purple_hits(text)))
    if path != CONSOLE_TOKENS:
        found.append((f"No color literal outside {CONSOLE_TOKENS}. Name a token.",
                      rules.line_hits(text, rules.COLOR_LITERAL)))
    return [(rule, hits) for rule, hits in found if hits]


def last_heading(body):
    """The last second-level heading outside a code block, as xtask/src/docs.rs reads it."""
    in_fence, last = False, None
    for line in body.splitlines():
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
        elif not in_fence and line.startswith("## "):
            last = line[3:].strip()
    return last


def doc_file_violations(path):
    """Whole-file rules for documentation, read off disk after the write landed."""
    try:
        body = open(os.path.join(project_dir(), path)).read()
    except OSError:
        return []
    found = []
    if last_heading(body) != "Keywords":
        found.append(("Every documentation file ends with a '## Keywords' section.", [(0, "")]))
    if TUTORIAL.search(path) and not re.match(r"---\ncovers:", body):
        found.append(("A tutorial opens with front matter whose first key is covers:, listing "
                      "the CLI commands and protocol methods it teaches.", [(0, "")]))
    return found


def duplicate_names(path, text):
    """Function names this write defines that another Rust file already defines."""
    names = set(re.findall(r"\bfn\s+([a-z_][a-z0-9_]*)", text)) - COMMON_FN
    if not names or RUST_TEST.search(path):
        return []
    root = project_dir()
    hits = []
    for top in ("crates", "xtask"):
        for folder, _, files in os.walk(os.path.join(root, top)):
            for name in files:
                full = os.path.join(folder, name)
                other = os.path.relpath(full, root)
                if not name.endswith(".rs") or other == path or RUST_TEST.search(other):
                    continue
                try:
                    source = open(full).read()
                except OSError:
                    continue
                hits += [(fn, other) for fn in names if re.search(rf"\bfn\s+{fn}\b", source)]
    return hits


def report(path, found):
    print(f"Rule violations in what you just wrote to {path}:", file=sys.stderr)
    for rule, hits in found:
        print(f"\n  {rule}", file=sys.stderr)
        for n, line in hits[:6]:
            if n:
                print(f"    line {n} of the new text: {line}", file=sys.stderr)
        if len(hits) > 6:
            print(f"    and {len(hits) - 6} more", file=sys.stderr)
    print("\nFix these now, in this file, before anything else.", file=sys.stderr)
    return 2


def main():
    payload = read_payload(sys.stdin)
    tool = payload.get("tool_name")
    if tool not in WRITE_TOOLS:
        return 0
    tool_input = as_dict(payload.get("tool_input"))
    path = rel(as_text(tool_input.get("file_path")) or as_text(tool_input.get("notebook_path")))
    text = edit_text(tool, tool_input)
    if not path or os.path.isabs(path) or EXEMPT.search(path) or path in NOT_DOCS:
        return 0

    found = rules.copy_violations(path, text) if text.strip() else []
    if path.endswith(".rs"):
        found += rust_violations(path, text) + rust_file_violations(path)
    if CONSOLE.search(path):
        found += console_violations(path, text)
    if path.endswith(".md"):
        found += doc_file_violations(path)
    if found:
        return report(path, found)

    dupes = duplicate_names(path, text) if path.endswith(".rs") else []
    if dupes:
        listed = "; ".join(f"fn {fn} in {other}" for fn, other in dupes[:8])
        return advise("PostToolUse",
                      f"Possible duplication: {listed}. Read each one. If it does the same job, "
                      f"call it or extract the shared part, and delete the copy you just wrote.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
