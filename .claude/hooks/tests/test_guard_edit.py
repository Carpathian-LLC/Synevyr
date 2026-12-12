"""guard_edit.py: layout, plans and the palette gate."""
import unittest

import support

PALETTE = "Documentation/agent/design/palette.md"


class GuardEditTest(support.RepoCase):
    def refusal(self, rel_path, text="x", tool="Write", old=""):
        _, out, _ = self.run_hook("guard_edit.py", self.write_payload(rel_path, text, tool, old))
        return self.denied(out)


    def test_file_outside_the_layout_is_refused(self):
        self.assertIn("repository layout", self.refusal("src/main.rs"))
        self.assertIn("repository layout", self.refusal("scripts/build.sh"))

    def test_root_files_and_harness_files_are_inside_the_layout(self):
        self.assertIsNone(self.refusal(".claude/skills/x/SKILL.md"))
        self.assertIsNone(self.refusal("CLAUDE.md"))

    def test_cargo_config_folder_is_inside_the_layout(self):
        self.assertIsNone(self.refusal(".cargo/config.toml"))

    def test_tool_configs_live_hidden_at_the_root_and_the_old_names_are_loose_files(self):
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
        self.assertIsNone(self.refusal("console/src/App.tsx"))

    def test_only_the_user_can_approve_the_palette(self):
        self.transcript.user("Show me some palettes")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: option A\n"))
        self.transcript.user("I approve option B")
        self.assertIsNone(self.refusal(PALETTE, "Approved: option B\n"))

    def test_naming_the_option_in_a_palette_message_approves_it(self):
        self.transcript.user("Teal color pallete. Solid for console framework.")
        self.assertIsNone(self.refusal(PALETTE, "Approved: B. Routing Teal, 2026-11-25\n"))

    def test_naming_a_different_option_or_an_unrelated_message_does_not_approve(self):
        self.transcript.user("Teal color palette please")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: D. Relay Ember\n"))
        self.transcript.user("Fix the routing docs")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_words_from_the_approved_line_that_name_no_option_do_not_approve(self):
        line = "Approved: B. Routing Teal, chosen by the user on 2026-11-25.\n"
        self.transcript.user("Which colors does the user see first?")
        self.assertIn("Only the user", self.refusal(PALETTE, line))

    def test_approval_words_about_something_else_do_not_approve(self):
        self.transcript.user("Go with the second CLI layout")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_a_compaction_summary_is_not_the_users_message(self):
        self.transcript.user("Show me some palettes")
        self.transcript.rows.append({"type": "user", "isCompactSummary": True, "message": {
            "content": "Summary: the user will approve option B, the Teal palette, later."}})
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_approving_one_option_does_not_approve_another(self):
        self.transcript.user("I approve option A")
        self.assertIn("Only the user", self.refusal(PALETTE, "Approved: B. Routing Teal\n"))

    def test_an_edit_that_swaps_the_approved_option_needs_the_user(self):
        self.write(PALETTE, "# Palette\n\nApproved: B. Routing Teal\n\n## Keywords\n\npalette\n")
        self.transcript.user("Fix the table")
        refusal = self.refusal(PALETTE, "Approved: D. Relay Ember", "Edit",
                               "Approved: B. Routing Teal")
        self.assertIn("Only the user", refusal)
        self.assertIn("Only the user",
                      self.refusal(PALETTE, "D. Relay Ember", "Edit", "B. Routing Teal"))

    def test_rewriting_the_palette_doc_with_its_existing_approval_needs_no_new_one(self):
        body = "# Palette\n\nApproved: B. Routing Teal\n\n## Keywords\n\npalette\n"
        self.write(PALETTE, body)
        self.transcript.user("Fix the table")
        self.assertIsNone(self.refusal(PALETTE, body + "\nA fixed table.\n"))

    def test_a_case_variant_of_a_gated_path_is_gated(self):
        probe = self.root / "CaseProbe"
        probe.write_text("")
        if not (self.root / "caseprobe").exists():
            self.skipTest("case-sensitive filesystem: a case variant is a different file")
        self.write(PALETTE, "# Palette\n\n## Keywords\n\npalette\n")
        self.transcript.user("Show me some palettes")
        variant = "Documentation/AGENT/design/PALETTE.MD"
        self.assertIn("Only the user", self.refusal(variant, "Approved: B. Routing Teal\n"))

    def test_a_case_variant_of_a_missing_palette_doc_needs_the_user(self):
        self.transcript.user("Show me some palettes")
        variant = "Documentation/agent/design/Palette.md"
        self.assertIn("Only the user", self.refusal(variant, "Approved: B. Routing Teal\n"))

    def test_an_edit_that_creates_the_palette_doc_with_an_approval_needs_the_user(self):
        self.transcript.user("Show me some palettes")
        self.assertIn("Only the user",
                      self.refusal(PALETTE, "Approved: B. Routing Teal\n", "Edit", ""))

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
