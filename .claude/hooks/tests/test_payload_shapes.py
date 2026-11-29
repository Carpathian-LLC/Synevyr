"""Every hook survives a payload or transcript of an unexpected shape and keeps enforcing.

A hook that crashes exits 1, which Claude Code treats as a non-blocking error: the tool call
goes ahead with no gate at all. So a malformed field must read as absent, never as a crash.
"""
import json
import pathlib
import unittest

import support

HOOKS = ["session_start.py", "inject_rules.py", "guard_bash.py", "guard_edit.py", "review.py",
         "check_write.py", "verification.py", "check_reply.py"]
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
        payload = self.write_payload("crates/a/src/lib.rs", "fn f() {}\n")
        payload["transcript_path"] = self.junk_transcript()
        _, out, _ = self.run_hook("guard_edit.py", payload)
        self.assertIn("`maintainer`", self.denied(out))

    def test_a_transcript_cut_inside_a_character_does_not_disable_the_edit_gate(self):
        # Claude Code may still be appending the last line, so it can end halfway through a
        # character.
        path = pathlib.Path(self.tmp.name) / "partial.jsonl"
        path.write_bytes(b'{"type": "user", "message": {"content": "hi"}}\n'
                         b'{"type": "user", "x": "\xe2\x80')
        payload = self.write_payload("crates/a/src/lib.rs", "fn f() {}\n")
        payload["transcript_path"] = str(path)
        _, out, err = self.run_hook("guard_edit.py", payload)
        self.assertNotIn("Traceback", err)
        self.assertIn("`maintainer`", self.denied(out))


class SubagentContextTest(support.RepoCase):
    """A subagent's context holds only what it loaded itself, so the gate reads its own file."""

    def subagent(self, name):
        folder = self.transcript.path.with_suffix("") / "subagents"
        return support.Transcript(folder / f"agent-{name}.jsonl")

    def edit_as(self, agent_id):
        payload = self.write_payload("crates/router/src/lib.rs", "fn f() {}\n")
        payload["agent_id"] = agent_id
        _, out, _ = self.run_hook("guard_edit.py", payload)
        return self.denied(out)

    def test_skills_the_main_thread_loaded_do_not_cover_a_subagent(self):
        for skill in ("maintainer", "rust-code"):
            self.transcript.call("Skill", skill=skill)
        self.subagent("worker").save()
        self.assertIn("`maintainer`", self.edit_as("worker"))

    def test_skills_the_subagent_loaded_cover_its_own_edits(self):
        log = self.subagent("worker")
        for skill in ("maintainer", "rust-code"):
            log.call("Skill", skill=skill)
        log.save()
        self.assertIsNone(self.edit_as("worker"))


if __name__ == "__main__":
    unittest.main()
