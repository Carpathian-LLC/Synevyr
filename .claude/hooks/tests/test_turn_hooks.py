"""session_start.py: the session check at the start of each session."""
import unittest

import support


class TurnHookTest(support.RepoCase):
    def test_session_start_reports_tree_toolchain_and_palette(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        _, out, _ = self.run_hook("session_start.py", {})
        self.assertIn("1 uncommitted file(s): crates/a/src/lib.rs", out)
        self.assertIn("Rust toolchain", out)
        self.assertIn("Palette: not approved", out)


if __name__ == "__main__":
    unittest.main()
