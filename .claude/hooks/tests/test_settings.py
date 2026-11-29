"""settings.json: every hook is wired to the event and tools it guards.

A hook that is never wired, or wired to the wrong tool name, enforces nothing and fails no
other test, so the wiring itself is checked here.
"""
import json
import re
import unittest

import support

SETTINGS = support.HOOKS.parent / "settings.json"
WRITES = {"Write", "Edit", "MultiEdit", "NotebookEdit"}
EXPECTED = {
    "session_start.py": ("SessionStart", None),
    "inject_rules.py": ("UserPromptSubmit", None),
    "guard_bash.py": ("PreToolUse", {"Bash"}),
    "guard_edit.py": ("PreToolUse", WRITES),
    "review.py": ("PreToolUse", {"Agent"}),
    "check_write.py": ("PostToolUse", WRITES),
    "verification.py": ("PostToolUse", {"Bash"}),
    "check_reply.py": ("Stop", None),
}


def wiring():
    """{script: [(event, matcher)]} as settings.json declares it."""
    found = {}
    for event, groups in json.loads(SETTINGS.read_text())["hooks"].items():
        for group in groups:
            for hook in group["hooks"]:
                script = re.search(r"hooks/(\w+\.py)", hook["command"]).group(1)
                found.setdefault(script, []).append((event, group.get("matcher")))
    return found


class SettingsTest(unittest.TestCase):
    def test_every_hook_runs_on_its_event_for_exactly_its_tools(self):
        found = wiring()
        for script, (event, tools) in EXPECTED.items():
            with self.subTest(script=script):
                self.assertEqual(len(found.get(script, [])), 1, found.get(script))
                wired_event, matcher = found[script][0]
                self.assertEqual(wired_event, event)
                self.assertEqual(set(matcher.split("|")) if matcher else None, tools)

    def test_every_hook_script_with_a_main_is_wired(self):
        scripts = {p.name for p in support.HOOKS.glob("*.py")
                   if "def main(" in p.read_text() and p.name != "selftest.py"}
        self.assertEqual(scripts, set(EXPECTED))


if __name__ == "__main__":
    unittest.main()
