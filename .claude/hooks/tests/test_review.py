"""review.py: reviewer launches are briefed cleanly, and review stamps follow file content."""
import json
import os
import time
import unittest

import support
from review import STAMPS, launch_refusal, unreviewed


class LaunchTest(unittest.TestCase):
    loaded = [("Skill", {"skill": "independent-review"})]

    def test_non_review_agents_are_not_gated(self):
        self.assertIsNone(launch_refusal({"subagent_type": "Explore", "prompt": "find x"}, []))

    def test_review_needs_the_skill(self):
        self.assertIn("independent-review",
                      launch_refusal({"subagent_type": "reviewer", "prompt": "x"}, []))

    def test_general_agent_review_must_follow_reviewer_md(self):
        inp = {"subagent_type": "general-purpose", "description": "Review: router",
               "prompt": "look"}
        self.assertIn("reviewer.md", launch_refusal(inp, self.loaded))

    def test_brief_carrying_a_verdict_is_refused(self):
        for prompt in ("All tests pass, check style", "42 tests passed",
                       "the other agent fixed it", "already verified",
                       "The tests passed.", "all tests passed", "tests passing"):
            with self.subTest(prompt=prompt):
                self.assertIn("verdict", launch_refusal(
                    {"subagent_type": "reviewer", "prompt": prompt}, self.loaded))

    def test_clean_brief_passes(self):
        brief = {"subagent_type": "reviewer",
                 "prompt": "Files: crates/a. The user asked: add routing."}
        self.assertIsNone(launch_refusal(brief, self.loaded))


class LaunchHookTest(support.RepoCase):
    def test_a_subagent_launching_a_reviewer_needs_the_skill_in_its_own_context(self):
        self.transcript.call("Skill", skill="independent-review")
        sub = support.Transcript(
            self.transcript.path.with_suffix("") / "subagents" / "agent-w.jsonl")
        sub.save()
        payload = {"tool_name": "Agent", "agent_id": "w",
                   "tool_input": {"subagent_type": "reviewer", "prompt": "Files: crates/a."}}
        self.assertIn("independent-review",
                      self.denied(self.run_hook("review.py", dict(payload))[1]))
        sub.call("Skill", skill="independent-review").save()
        self.assertIsNone(self.denied(self.run_hook("review.py", dict(payload))[1]))


class ReviewStampTest(support.RepoCase):
    def reviewer_log(self, name, finished=True, agent_type="reviewer"):
        folder = self.transcript.path.parent / "session" / "subagents"
        folder.mkdir(parents=True, exist_ok=True)
        meta = {"agentType": agent_type, "finished": finished}
        (folder / f"agent-{name}.meta.json").write_text(json.dumps(meta))
        return support.Transcript(folder / f"agent-{name}.jsonl")

    def reviewer(self, name, reads_at, *paths, finished=True):
        log = self.reviewer_log(name, finished)
        for path in paths:
            log.call("Read", when=reads_at, file_path=str(self.root / path))
        log.save()

    def test_session_edit_is_unreviewed_until_a_reviewer_reads_it(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.call("Write", file_path=str(self.root / "crates/a/src/lib.rs"),
                             content="fn f() {}\n")
        transcript = self.transcript.save()
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])
        self.reviewer("one", support.iso(30), "crates/a/src/lib.rs")
        self.assertEqual(unreviewed(transcript), [])

    def test_unfinished_reviewer_does_not_count(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.call("Write", file_path=str(self.root / "crates/a/src/lib.rs"),
                             content="fn f() {}\n")
        transcript = self.transcript.save()
        self.reviewer("one", support.iso(30), "crates/a/src/lib.rs", finished=False)
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_a_read_by_an_agent_that_is_not_a_reviewer_does_not_count(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.call("Write", file_path=path, content="fn f() {}\n")
        transcript = self.transcript.save()
        self.reviewer_log("one", agent_type="Explore").call(
            "Read", when=support.iso(30), file_path=path).save()
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_edit_after_the_review_reopens_it(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.call("Write", file_path=path, content="fn f() {}\n")
        transcript = self.transcript.save()
        self.reviewer("one", support.iso(30), "crates/a/src/lib.rs")
        self.assertEqual(unreviewed(transcript), [])
        self.write("crates/a/src/lib.rs", "fn g() {}\n")
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_read_before_the_last_change_does_not_count(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        future = time.time() + 120
        os.utime(path, (future, future))
        self.transcript.call("Write", file_path=path, content="fn f() {}\n")
        transcript = self.transcript.save()
        self.reviewer("one", support.iso(0), "crates/a/src/lib.rs")
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_a_resumed_reviewer_counts_its_later_reads(self):
        first = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        second = self.write("crates/b/src/lib.rs", "fn g() {}\n")
        future = time.time() + 120
        os.utime(second, (future, future))
        self.transcript.call("Write", file_path=first, content="fn f() {}\n")
        self.transcript.call("Write", file_path=second, content="fn g() {}\n")
        transcript = self.transcript.save()
        log = self.reviewer_log("one")
        log.call("Read", when=support.iso(30), file_path=first).save()
        self.assertEqual(unreviewed(transcript), ["crates/b/src/lib.rs"])
        log.call("Read", when=support.iso(240), file_path=second).save()
        self.assertEqual(unreviewed(transcript), [])

    def test_a_reviewer_log_that_keeps_growing_keeps_one_entry_in_the_review_state(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.call("Write", file_path=path, content="fn f() {}\n")
        transcript = self.transcript.save()
        log = self.reviewer_log("one")
        for seconds in (30, 60, 90):
            log.call("Read", when=support.iso(seconds), file_path=path).save()
            unreviewed(transcript)
        state = json.loads((self.state / STAMPS).read_text())
        self.assertEqual(len(state["processed"]), 1)

    def shell_reviewer(self, name, *commands):
        log = self.reviewer_log(name)
        for command in commands:
            log.call("Bash", when=support.iso(30), command=command)
        log.save()

    def written(self, rel_path):
        path = self.write(rel_path, "fn f() {}\n")
        self.transcript.call("Write", file_path=path, content="fn f() {}\n")
        return self.transcript.save()

    def test_a_search_or_a_line_count_is_not_a_read(self):
        transcript = self.written("crates/a/src/lib.rs")
        lib = self.root / "crates/a/src/lib.rs"
        self.shell_reviewer("one", f"grep -rn f {self.root / 'crates'}", f"grep -n f {lib}",
                            f"rg f {lib}", f"wc -l {lib}")
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_git_diff_of_an_untracked_file_is_not_a_read(self):
        transcript = self.written("crates/a/src/lib.rs")
        self.shell_reviewer("one", "git diff crates/a/src/lib.rs", "git diff crates/")
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def tracked_then_changed(self, rel_path):
        self.write(rel_path, "fn f() {}\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "base")
        path = self.write(rel_path, "fn g() {}\n")
        self.transcript.call("Edit", file_path=path, old_string="f", new_string="g")
        return self.transcript.save()

    def test_git_diff_of_a_folder_reads_its_tracked_changes(self):
        transcript = self.tracked_then_changed("crates/a/src/lib.rs")
        self.shell_reviewer("one", "git diff crates/")
        self.assertEqual(unreviewed(transcript), [])

    def test_git_output_that_is_not_the_working_change_is_not_a_read(self):
        transcript = self.tracked_then_changed("crates/a/src/lib.rs")
        self.shell_reviewer("one", "git show HEAD -- crates/a/src/lib.rs",
                            "git show HEAD:crates/a/src/lib.rs",
                            "git log --grep diff crates/a/src/lib.rs")
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_git_diff_that_prints_no_patch_is_not_a_read(self):
        transcript = self.tracked_then_changed("crates/a/src/lib.rs")
        self.shell_reviewer("one", "git diff --stat=200 crates/", "git diff --quiet crates/",
                            "git diff --no-patch crates/", "git diff -s crates/",
                            "git diff --dirstat crates/", "git diff --compact-summary crates/",
                            "git diff --raw crates/", "git diff --name-only crates/")
        self.assertEqual(unreviewed(transcript), ["crates/a/src/lib.rs"])

    def test_git_diff_after_a_global_option_reads_the_change(self):
        transcript = self.tracked_then_changed("crates/a/src/lib.rs")
        self.shell_reviewer("one", f"git -C {self.root} --no-pager diff crates/a/src/lib.rs")
        self.assertEqual(unreviewed(transcript), [])

    def test_files_this_session_did_not_write_are_not_owed(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.assertEqual(unreviewed(self.transcript.save()), [])


if __name__ == "__main__":
    unittest.main()
