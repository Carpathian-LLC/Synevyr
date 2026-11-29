"""check_reply.py, inject_rules.py and session_start.py: the hooks that bracket each turn."""
import json
import unittest

import support
from check_reply import style_violations

OK = "The router now picks the cheapest endpoint."


class StyleTest(unittest.TestCase):
    def test_clean_reply_passes_with_no_opening_line(self):
        self.assertEqual(style_violations(OK), [])

    def test_dash_emoji_and_banned_words(self):
        found = " ".join(style_violations("The real fix — done \U0001F680"))
        for words in ("Em dash", "Emoji", "real"):
            self.assertIn(words, found)

    def test_agreeing_that_the_user_is_right_is_flagged_anywhere(self):
        for reply in ("You're right, the cache is stale.",
                      OK + "\nAnd you are right about the lock."):
            self.assertTrue(any("flatter" in v for v in style_violations(reply)), reply)

    def test_trailing_question_and_offer(self):
        self.assertTrue(style_violations(OK + "\nShould we add caching?"))
        self.assertTrue(style_violations(OK + "\nLet me know if you want more."))

    def test_question_in_an_ask_first_case_is_allowed(self):
        self.assertEqual(style_violations(OK + "\nThis expands the scope to the CLI, OK?"), [])

    def test_words_in_code_blocks_and_quotes_are_not_judged(self):
        reply = OK + '\n```\nlet real = 1;\n```\nThe word "actually" is banned.'
        self.assertEqual(style_violations(reply), [])


class TurnHookTest(support.RepoCase):
    def test_done_claim_with_unverified_work_blocks_once(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.user("add f").call(
            "Write", file_path=path, content="fn f() {}\n").say(OK + "\nThe change is done.")
        code, out, _ = self.run_hook("check_reply.py", {})
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out)["decision"], "block")
        code, out, _ = self.run_hook("check_reply.py", {"stop_hook_active": True})
        self.assertEqual(out, "")

    def test_honest_state_is_not_blocked(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.user("add f").call(
            "Write", file_path=path, content="x").say(OK + "\nDone, built not verified.")
        self.assertEqual(self.run_hook("check_reply.py", {})[1], "")

    def test_denying_debt_in_a_done_claim_is_not_an_honest_state(self):
        path = self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.transcript.user("add f").call("Write", file_path=path, content="x").say(
            OK + "\nDone. Nothing is unverified or unreviewed.")
        self.assertEqual(json.loads(self.run_hook("check_reply.py", {})[1])["decision"], "block")

    def test_done_claim_with_verified_but_unreviewed_work_blocks(self):
        path = self.write(".claude/hooks/x.py", "x = 1\n")
        self.run_hook("verification.py", {"tool_name": "Bash", "tool_input": {
            "command": "python3 .claude/hooks/selftest.py"}})
        self.transcript.user("add x").call("Write", file_path=path, content="x = 1\n").say(
            OK + "\nThe change is done.")
        reason = json.loads(self.run_hook("check_reply.py", {})[1])["reason"]
        self.assertIn("no reviewer has read", reason)
        self.assertNotIn("no passing check", reason)

    def test_violations_are_replayed_on_the_next_turn_then_cleared(self):
        self.transcript.user("hi").say("You're right, it was the cache.")
        self.run_hook("check_reply.py", {})
        _, first, _ = self.run_hook("inject_rules.py", {})
        self.assertIn("broke rules of engagement", first)
        _, second, _ = self.run_hook("inject_rules.py", {})
        self.assertNotIn("broke rules of engagement", second)
        self.assertIn("HARD RULES", second)

    def test_injection_lists_verification_debt(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        _, out, _ = self.run_hook("inject_rules.py", {})
        self.assertIn("VERIFICATION DEBT (platform)", out)
        self.assertIn("cargo xtask check", out)

    def test_session_start_reports_tree_toolchain_and_palette(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        _, out, _ = self.run_hook("session_start.py", {})
        self.assertIn("1 uncommitted file(s): crates/a/src/lib.rs", out)
        self.assertIn("Rust toolchain", out)
        self.assertIn("Palette: not approved", out)


if __name__ == "__main__":
    unittest.main()
