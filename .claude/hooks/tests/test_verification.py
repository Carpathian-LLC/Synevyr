"""verification.py: a passing check stamps its domain's changed files at their content."""
import shutil
import subprocess
import sys
import unittest

import support
from _shared import domain_of
from verification import domain_for_command, unverified


class DomainForCommandTest(unittest.TestCase):
    def test_exact_check_commands_map_to_their_domains(self):
        self.assertEqual(domain_for_command("cargo xtask check"), "platform")
        self.assertEqual(domain_for_command("  python3 .claude/hooks/selftest.py "), "hooks")

    def test_workspace_code_and_config_belong_to_the_platform_check(self):
        for path in ("crates/a/src/lib.rs", "xtask/src/main.rs", ".cargo/config.toml", "Cargo.toml",
                     "Cargo.lock", ".rustfmt.toml", ".clippy.toml", ".deny.toml",
                     "rust-toolchain.toml"):
            with self.subTest(path=path):
                self.assertEqual(domain_of(path), "platform")
        self.assertIsNone(domain_of("crates.md"))

    def test_piped_chained_or_altered_commands_are_never_trusted(self):
        for command in ("cargo xtask check | tail", "cargo xtask check; true",
                        "cargo xtask check && ls",
                        "cargo xtask check -p router", "cargo test", "echo $(cargo xtask check)"):
            with self.subTest(command=command):
                self.assertIsNone(domain_for_command(command))


class SelftestTest(support.RepoCase):
    def test_a_suite_that_finds_no_tests_fails(self):
        hooks = self.root / ".claude/hooks"
        (hooks / "tests").mkdir(parents=True)
        shutil.copy(support.HOOKS / "selftest.py", hooks / "selftest.py")
        done = subprocess.run([sys.executable, str(hooks / "selftest.py")],
                              capture_output=True, timeout=60)
        self.assertNotEqual(done.returncode, 0)


class VerificationTest(support.RepoCase):
    def passed(self, command):
        return self.run_hook(
            "verification.py", {"tool_name": "Bash", "tool_input": {"command": command}})

    def test_changed_code_is_unverified_until_its_check_passes(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.write(".claude/hooks/x.py", "x = 1\n")
        self.write("Documentation/user/a.md", "# A\n")
        self.assertEqual(unverified(), {"platform": ["crates/a/src/lib.rs"],
                                        "hooks": [".claude/hooks/x.py"]})
        self.passed("cargo xtask check")
        self.assertEqual(unverified(), {"hooks": [".claude/hooks/x.py"]})

    def test_a_later_edit_reopens_the_debt(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.passed("cargo xtask check")
        self.assertEqual(unverified(), {})
        self.write("crates/a/src/lib.rs", "fn g() {}\n")
        self.assertEqual(unverified(), {"platform": ["crates/a/src/lib.rs"]})

    def test_a_piped_check_stamps_nothing(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.passed("cargo xtask check | tail -5")
        self.assertIn("platform", unverified())

    def test_a_check_started_in_the_background_stamps_nothing(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.run_hook("verification.py", {"tool_name": "Bash", "tool_input": {
            "command": "cargo xtask check", "run_in_background": True}})
        self.assertIn("platform", unverified())

    def test_committed_work_leaves_the_ledger(self):
        self.write("crates/a/src/lib.rs", "fn f() {}\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "x")
        self.assertEqual(unverified(), {})


if __name__ == "__main__":
    unittest.main()
