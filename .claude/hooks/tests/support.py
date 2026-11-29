"""Fixtures shared by the hook tests: a throwaway git repo, a transcript, and a hook runner.

Every test points CLAUDE_PROJECT_DIR and SYNEVYR_HOOK_STATE at temp folders, so no test reads or
clears the state of a live session.
"""
import datetime
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

HOOKS = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HOOKS))


def iso(offset_seconds=0.0):
    moment = (datetime.datetime.now(datetime.timezone.utc)
              + datetime.timedelta(seconds=offset_seconds))
    return moment.isoformat().replace("+00:00", "Z")


class Transcript:
    """Builds a JSONL transcript the way Claude Code writes one."""

    def __init__(self, path):
        self.path = pathlib.Path(path)
        self.rows = []
        self.ids = 0

    def user(self, text):
        self.rows.append({"type": "user", "message": {"content": text}})
        return self

    def say(self, text):
        self.rows.append({"type": "assistant",
                          "message": {"content": [{"type": "text", "text": text}]}})
        return self

    def call(self, name, when=None, failed=False, **inp):
        self.ids += 1
        tool_id = f"t{self.ids}"
        stamp = when or iso()
        self.rows.append({"type": "assistant", "timestamp": stamp,
                          "message": {"content": [{"type": "tool_use", "id": tool_id,
                                                   "name": name, "input": inp}]}})
        result = {"type": "tool_result", "tool_use_id": tool_id}
        if failed:
            result["is_error"] = True
        self.rows.append({"type": "user", "timestamp": stamp, "message": {"content": [result]}})
        return self

    def save(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.path.write_text("\n".join(json.dumps(r) for r in self.rows) + "\n")
        return str(self.path)


class RepoCase(unittest.TestCase):
    """A test with its own git repo and hook state."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name) / "repo"
        self.root.mkdir()
        self.state = pathlib.Path(self.tmp.name) / "state"
        self.env = {"CLAUDE_PROJECT_DIR": str(self.root), "SYNEVYR_HOOK_STATE": str(self.state)}
        self.saved_env = {k: os.environ.get(k) for k in self.env}
        os.environ.update(self.env)
        self.git("init", "-q")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "user.name", "test")
        self.write("README.md", "# Test\n\n## Keywords\n\ntest\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "init")
        self.transcript = Transcript(pathlib.Path(self.tmp.name) / "projects" / "session.jsonl")

    def tearDown(self):
        for key, value in self.saved_env.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
        self.tmp.cleanup()

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.root), *args], check=True, capture_output=True)

    def write(self, rel_path, text):
        path = self.root / rel_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return str(path)

    def run_hook(self, script, payload):
        """(exit code, stdout, stderr) of a hook run as Claude Code runs it."""
        payload.setdefault("session_id", "test-session")
        payload.setdefault("transcript_path", self.transcript.save())
        done = subprocess.run(
            [sys.executable, str(HOOKS / script)], input=json.dumps(payload),
            capture_output=True, text=True, env={**os.environ, **self.env}, timeout=60,
        )
        return done.returncode, done.stdout, done.stderr

    def write_payload(self, rel_path, text, tool="Write", old=""):
        full = str(self.root / rel_path)
        if tool == "Write":
            return {"tool_name": "Write", "tool_input": {"file_path": full, "content": text}}
        return {"tool_name": "Edit",
                "tool_input": {"file_path": full, "old_string": old, "new_string": text}}

    def denied(self, stdout):
        if not stdout.strip():
            return None
        out = json.loads(stdout)["hookSpecificOutput"]
        return out["permissionDecisionReason"] if out.get("permissionDecision") == "deny" else None
