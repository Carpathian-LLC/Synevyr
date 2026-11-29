"""guard_edit.py: layout, plans, the palette gate, area skills and standards."""
import unittest

import support

CODING = "Documentation/agent/standards/coding.md"
TESTING = "Documentation/agent/standards/testing.md"
PALETTE = "Documentation/agent/design/palette.md"


class GuardEditTest(support.RepoCase):
    def refusal(self, rel_path, text="x", tool="Write", old=""):
        _, out, _ = self.run_hook("guard_edit.py", self.write_payload(rel_path, text, tool, old))
        return self.denied(out)

    def with_skills(self, *skills):
        for skill in skills:
            self.transcript.call("Skill", skill=skill)

    def test_file_outside_the_layout_is_refused(self):
        self.assertIn("repository layout", self.refusal("src/main.rs"))
        self.assertIn("repository layout", self.refusal("scripts/build.sh"))

    def test_root_files_and_harness_files_are_inside_the_layout(self):
        self.assertIsNone(self.refusal(".claude/skills/x/SKILL.md"))
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.call("Read", file_path="Documentation/agent/standards/documentation.md")
        self.transcript.call("Read", file_path="Documentation/agent/standards/tone-and-copy.md")
        self.assertIsNone(self.refusal("CLAUDE.md"))

    def test_cargo_config_folder_is_inside_the_layout(self):
        self.with_skills("maintainer")
        self.assertIsNone(self.refusal(".cargo/config.toml"))

    def test_tool_configs_live_hidden_at_the_root_and_the_old_names_are_loose_files(self):
        self.with_skills("maintainer", "rust-code")
        self.transcript.call("Read", file_path=CODING)
        for kept in (".rustfmt.toml", ".clippy.toml", ".deny.toml", "rust-toolchain.toml"):
            self.assertIsNone(self.refusal(kept), kept)
        for loose in ("rustfmt.toml", "clippy.toml", "deny.toml", "claude_preflight.md"):
            self.assertIn("repository layout", self.refusal(loose), loose)

    def test_plan_file_is_refused_outside_documentation(self):
        self.assertIn("inline in chat", self.refusal("crates/router/PLAN.md"))

    def test_console_is_closed_until_a_palette_is_approved(self):
        self.assertIn("approves a palette", self.refusal("console/src/App.tsx"))
        self.write(PALETTE,
                   "# Palette\n\nApproved: option B, 2026-11-24\n\n## Keywords\n\npalette\n")
        self.with_skills("maintainer", "console")
        self.assertIsNone(self.refusal("console/src/App.tsx"))

    def test_only_the_user_can_approve_the_palette(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Show me some palettes")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: option A\n"))
        self.transcript.user("I approve option B")
        self.assertIsNone(self.refusal(PALETTE, "Approved: option B\n"))

    def test_naming_the_option_in_a_palette_message_approves_it(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Teal color pallete. Solid for console framework.")
        self.assertIsNone(self.refusal(PALETTE, "Approved: B. Routing Teal, 2026-11-25\n"))

    def test_naming_a_different_option_or_an_unrelated_message_does_not_approve(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Teal color palette please")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: D. Relay Ember\n"))
        self.transcript.user("Fix the routing docs")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_words_from_the_approved_line_that_name_no_option_do_not_approve(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        line = "Approved: B. Routing Teal, chosen by the user on 2026-11-25.\n"
        self.transcript.user("Which colors does the user see first?")
        self.assertIn("Only the user", self.refusal(PALETTE, line))

    def test_approval_words_about_something_else_do_not_approve(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Go with the second CLI layout")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_a_compaction_summary_is_not_the_users_message(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Show me some palettes")
        self.transcript.rows.append({"type": "user", "isCompactSummary": True, "message": {
            "content": "Summary: the user will approve option B, the Teal palette, later."}})
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_approving_one_option_does_not_approve_another(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("I approve option A")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_an_edit_that_swaps_the_approved_option_needs_the_user(self):
        self.write(PALETTE, "# Palette\n\nApproved: B. Routing Teal\n\n## Keywords\n\npalette\n")
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Fix the table")
        refusal = self.refusal(PALETTE, "Approved: D. Relay Ember", "Edit",
                               "Approved: B. Routing Teal")
        self.assertIn("Only the user", refusal)
        self.assertIn("Only the user",
                      self.refusal(PALETTE, "D. Relay Ember", "Edit", "B. Routing Teal"))

    def test_rewriting_the_palette_doc_with_its_existing_approval_needs_no_new_one(self):
        body = "# Palette\n\nApproved: B. Routing Teal\n\n## Keywords\n\npalette\n"
        self.write(PALETTE, body)
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Fix the table")
        self.assertIsNone(self.refusal(PALETTE, body + "\nA fixed table.\n"))

    def test_a_case_variant_of_a_gated_path_is_gated(self):
        probe = self.root / "CaseProbe"
        probe.write_text("")
        if not (self.root / "caseprobe").exists():
            self.skipTest("case-sensitive filesystem: a case variant is a different file")
        self.write(PALETTE, "# Palette\n\n## Keywords\n\npalette\n")
        self.write("crates/router/src/lib.rs", "fn f() {}\n")
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Show me some palettes")
        variant = "Documentation/AGENT/design/PALETTE.MD"
        self.assertIn("Only the user", self.refusal(variant, "Approved: B. Routing Teal\n"))
        self.assertIn("`rust-code`", self.refusal("crates/router/src/LIB.RS"))

    def test_a_case_variant_of_a_missing_palette_doc_needs_the_user(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Show me some palettes")
        variant = "Documentation/agent/design/Palette.md"
        self.assertIn("Only the user", self.refusal(variant, "Approved: B. Routing Teal\n"))

    def test_an_edit_that_creates_the_palette_doc_with_an_approval_needs_the_user(self):
        self.with_skills("maintainer", "docs-and-tutorials")
        self.transcript.user("Show me some palettes")
        self.assertIn("Only the user",
                      self.refusal(PALETTE, "Approved: B. Routing Teal\n", "Edit", ""))

    def test_listing_or_counting_a_standard_is_not_reading_it(self):
        self.write(CODING, "# Coding\n\n## Keywords\n\ncoding\n")
        self.with_skills("maintainer", "rust-code")
        for command in (f"ls {CODING}", f"wc -l {CODING}", f"git log --oneline -- {CODING}",
                        f"cat crates/router/{CODING}"):
            self.transcript.call("Bash", command=command)
        self.assertIn("coding.md", self.refusal("crates/router/src/lib.rs"))
        self.transcript.call("Bash", command=f"cat ./{CODING} | head -40")
        self.assertIsNone(self.refusal("crates/router/src/lib.rs"))

    def test_hook_state_is_never_written_by_a_tool(self):
        self.assertIn("hook state", self.refusal(".claude/hooks/.state/verification.json", "{}"))

    def test_a_file_that_shares_the_standard_name_is_not_the_standard(self):
        self.write(CODING, "# Coding\n\n## Keywords\n\ncoding\n")
        self.with_skills("maintainer", "rust-code")
        self.transcript.call("Read", file_path=str(self.root / "crates/router/coding.md"))
        self.assertIn("coding.md", self.refusal("crates/router/src/lib.rs"))

    def test_rust_edit_needs_maintainer_and_rust_skills_then_the_standard(self):
        self.write(CODING, "# Coding\n\n## Keywords\n\ncoding\n")
        self.assertIn("`maintainer`", self.refusal("crates/router/src/lib.rs"))
        self.with_skills("maintainer", "rust-code")
        self.assertIn("coding.md", self.refusal("crates/router/src/lib.rs"))
        self.transcript.call("Read", file_path=str(self.root / CODING))
        self.assertIsNone(self.refusal("crates/router/src/lib.rs"))

    def test_a_failed_skill_load_does_not_count(self):
        self.transcript.call("Skill", failed=True, skill="maintainer")
        self.transcript.call("Skill", skill="rust-code")
        self.assertIn("`maintainer`", self.refusal("crates/router/src/lib.rs"))

    def test_reading_a_skill_file_in_full_counts_as_loading_it(self):
        self.transcript.call("Read",
                             file_path=str(self.root / ".claude/skills/maintainer/SKILL.md"))
        self.transcript.call("Read", file_path=".claude/skills/rust-code/SKILL.md", limit=5)
        self.assertIn("`rust-code`", self.refusal("crates/router/src/lib.rs"))
        self.transcript.call("Read", file_path=".claude/skills/rust-code/SKILL.md")
        self.assertIsNone(self.refusal("crates/router/src/lib.rs"))

    def test_a_skill_file_of_another_repo_is_not_the_skill(self):
        self.with_skills("rust-code")
        self.transcript.call(
            "Read", file_path="/elsewhere/other-repo/.claude/skills/maintainer/SKILL.md")
        self.assertIn("`maintainer`", self.refusal("crates/router/src/lib.rs"))

    def test_a_standard_read_on_a_later_line_of_a_command_counts(self):
        self.write(CODING, "# Coding\n\n## Keywords\n\ncoding\n")
        self.with_skills("maintainer", "rust-code")
        self.transcript.call("Bash", command=f"cd {self.root}\ncat {CODING}")
        self.assertIsNone(self.refusal("crates/router/src/lib.rs"))

    def test_a_failed_read_of_a_standard_does_not_count(self):
        self.write(CODING, "# Coding\n\n## Keywords\n\ncoding\n")
        self.with_skills("maintainer", "rust-code")
        self.transcript.call("Read", failed=True, file_path=CODING)
        self.assertIn("coding.md", self.refusal("crates/router/src/lib.rs"))

    def test_a_standard_not_yet_written_is_not_required_reading(self):
        self.with_skills("maintainer", "rust-code")
        self.assertIsNone(self.refusal("crates/router/src/lib.rs"))

    def test_test_code_needs_the_testing_skill_by_path_or_content(self):
        self.write(TESTING, "# Testing\n\n## Keywords\n\ntesting\n")
        self.with_skills("maintainer", "rust-code")
        self.transcript.call("Read", file_path=CODING)
        self.assertIn("`testing`", self.refusal("crates/router/src/tests.rs"))
        self.assertIn("`testing`",
                      self.refusal("crates/router/src/lib.rs", "#[cfg(test)]\nmod tests;"))
        self.with_skills("testing")
        self.assertIn("testing.md", self.refusal("crates/router/src/tests.rs"))
        self.transcript.call("Bash", command=f"sed -n 1,80p {TESTING}")
        self.assertIsNone(self.refusal("crates/router/src/tests.rs"))

    def test_a_file_in_no_area_still_needs_the_maintainer_skill(self):
        self.assertIn("`maintainer`", self.refusal(".github/workflows/ci.yml"))
        self.assertIn("`maintainer`", self.refusal(".gitignore"))
        self.with_skills("maintainer")
        self.assertIsNone(self.refusal(".github/workflows/ci.yml"))

    def test_doc_edit_needs_the_docs_skill_then_both_writing_standards(self):
        for doc in ("documentation.md", "tone-and-copy.md"):
            self.write(f"Documentation/agent/standards/{doc}", "# Doc\n\n## Keywords\n\ndoc\n")
        self.with_skills("maintainer")
        self.assertIn("`docs-and-tutorials`", self.refusal("Documentation/user/a.md"))
        self.with_skills("docs-and-tutorials")
        self.transcript.call("Read", file_path="Documentation/agent/standards/documentation.md")
        self.assertIn("tone-and-copy.md", self.refusal("Documentation/user/a.md"))
        self.transcript.call("Read", file_path="Documentation/agent/standards/tone-and-copy.md")
        self.assertIsNone(self.refusal("Documentation/user/a.md"))

    def test_console_edit_needs_the_console_skill(self):
        self.write(PALETTE,
                   "# Palette\n\nApproved: option B, 2026-11-24\n\n## Keywords\n\npalette\n")
        self.with_skills("maintainer")
        self.assertIn("`console`", self.refusal("console/src/App.tsx"))

    def test_protocol_crate_needs_the_protocol_skill(self):
        self.with_skills("maintainer", "rust-code")
        self.transcript.call("Read", file_path=CODING)
        self.assertIn("`protocol-change`", self.refusal("crates/protocol/src/lib.rs"))

    def test_other_tools_and_paths_outside_the_repo_are_ignored(self):
        _, out, _ = self.run_hook(
            "guard_edit.py", {"tool_name": "Read", "tool_input": {"file_path": "x"}})
        self.assertEqual(out, "")
        _, out, _ = self.run_hook(
            "guard_edit.py",
            {"tool_name": "Write", "tool_input": {"file_path": "/tmp/x.rs", "content": "x"}})
        self.assertEqual(out, "")


if __name__ == "__main__":
    unittest.main()
