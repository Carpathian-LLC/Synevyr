"""Every hook survives a payload or transcript of an unexpected shape and keeps enforcing.

A hook that crashes exits 1, which Claude Code treats as a non-blocking error: the tool call
goes ahead with no gate at all. So a malformed field must read as absent, never as a crash.
"""
import json
import pathlib
import unittest

import support

PALETTE = "Documentation/agent/design/palette.md"

HOOKS = ["session_start.py", "guard_bash.py", "guard_edit.py", "check_write.py"]
JUNK_ROWS = [1, None, [], "text", {"type": "user", "message": "text"},
             {"type": "user", "origin": "human", "message": {"content": [None]}},
             {"type": "user", "message": {"content": [{"type": "text", "text": None}]}},
             {"type": "assistant", "message": {"content": "text"}},
             {"type": "assistant",
              "message": {"content": [{"type": "tool_use", "name": 5, "input": "x"}]}}]


class PayloadShapeTest(support.RepoCase):
    def junk_transcript(self):
        path = pathlib.Path(self.tmp.name) / "junk.jsonl"
        path.write_text("\n".join(json.dumps(row) for row in JUNK_ROWS) + "\n")
        return str(path)

    def payloads(self):
        target = str(self.root / "crates/a/src/lib.rs")
        junk = self.junk_transcript()
        return [
            {"tool_name": "Bash", "tool_input": "ls"},
            {"tool_name": "Bash", "tool_input": {"command": None}},
            {"tool_name": "Bash", "tool_input": {"command": ["ls"]}},
            {"tool_name": "Write", "tool_input": {"file_path": 5, "content": "x"}},
            {"tool_name": "Write", "tool_input": {"file_path": target, "content": 5}},
            {"tool_name": "MultiEdit", "tool_input": {"file_path": target, "edits": None}},
            {"tool_name": "MultiEdit",
             "tool_input": {"file_path": target, "edits": [None, {"new_string": None}]}},
            {"tool_name": "Agent", "tool_input": {"subagent_type": "reviewer", "prompt": None}},
            {"session_id": 5, "transcript_path": 5, "agent_id": 7},
            {"tool_name": "Write", "transcript_path": junk,
             "tool_input": {"file_path": target, "content": "x"}},
            {"tool_name": "Agent", "transcript_path": junk,
             "tool_input": {"subagent_type": "reviewer", "prompt": "x"}},
            {"tool_name": "Bash", "transcript_path": junk, "tool_input": {"command": "ls"}},
        ]

    def test_hooks_never_crash_on_unexpected_shapes(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        for script in HOOKS:
            for payload in self.payloads():
                with self.subTest(script=script, payload=payload):
                    code, _, err = self.run_hook(script, dict(payload))
                    self.assertIn(code, (0, 2), err)
                    self.assertNotIn("Traceback", err)

    def test_junk_transcript_rows_do_not_disable_the_edit_gate(self):
        payload = self.write_payload(PALETTE, "Approved: B\n")
        payload["transcript_path"] = self.junk_transcript()
        _, out, _ = self.run_hook("guard_edit.py", payload)
        self.assertIn("Only the user", self.denied(out))

    def test_a_transcript_cut_inside_a_character_does_not_disable_the_edit_gate(self):
        # Claude Code may still be appending the last line, so it can end halfway through a
        # character.
        path = pathlib.Path(self.tmp.name) / "partial.jsonl"
        path.write_bytes(b'{"type": "user", "message": {"content": "hi"}}\n'
                         b'{"type": "user", "x": "\xe2\x80')
        payload = self.write_payload(PALETTE, "Approved: B\n")
        payload["transcript_path"] = str(path)
        _, out, err = self.run_hook("guard_edit.py", payload)
        self.assertNotIn("Traceback", err)
        self.assertIn("Only the user", self.denied(out))


if __name__ == "__main__":
    unittest.main()
