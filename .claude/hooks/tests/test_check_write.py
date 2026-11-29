"""check_write.py: what a tool wrote is held to the Rust, console and documentation rules."""
import json
import unittest

import support

DOC_END = "\n\n## Keywords\n\nexample\n"


class CheckWriteTest(support.RepoCase):
    def check(self, rel_path, text, tool="Write"):
        """Write the file to disk as the tool would have, then run the hook on that write."""
        self.write(rel_path, text)
        code, out, err = self.run_hook("check_write.py", self.write_payload(rel_path, text, tool))
        return code, out, err

    def assertBlocked(self, rel_path, text, words):
        code, _, err = self.check(rel_path, text)
        self.assertEqual(code, 2, err)
        self.assertIn(words, err)

    def assertPasses(self, rel_path, text):
        code, out, err = self.check(rel_path, text)
        self.assertEqual(code, 0, err)
        return out

    def test_unwrap_expect_and_panics_are_blocked_in_source(self):
        self.assertBlocked("crates/a/src/lib.rs", "fn f() { x.unwrap(); }\n", "unwrap()")
        self.assertBlocked("crates/a/src/lib.rs", "fn f() { x.expect(\"y\"); }\n", "expect()")
        self.assertBlocked("crates/a/src/lib.rs", "fn f() { todo!(); }\n", "todo!")

    def test_test_files_may_unwrap(self):
        self.assertPasses("crates/a/src/tests.rs", "fn t() { x.unwrap(); }\n")
        self.assertPasses("crates/a/tests/routing.rs", "fn t() { x.unwrap(); }\n")

    def test_allow_is_blocked_and_expect_with_reason_passes(self):
        self.assertBlocked("crates/a/src/lib.rs", "#[allow(dead_code)]\nfn f() {}\n", "expect(lint")
        self.assertPasses("crates/a/src/lib.rs",
                          '#[expect(dead_code, reason = "wired next")]\nfn f() {}\n')

    def test_printing_is_only_allowed_in_the_output_module(self):
        self.assertBlocked("crates/router/src/lib.rs", "fn f() { println!(\"x\"); }\n", "output.rs")
        self.assertPasses("crates/cli/src/output.rs",
                          "pub fn line(s: &str) { println!(\"{s}\"); }\n")
        self.assertPasses("xtask/src/output.rs",
                          "pub fn line(s: &str) { println!(\"{s}\"); }\n")
        self.assertBlocked("xtask/src/check.rs", "fn f() { println!(\"x\"); }\n", "output.rs")

    def test_env_fallback_and_unsafe_without_safety_are_blocked(self):
        self.assertBlocked("crates/a/src/lib.rs",
                           'fn f() { std::env::var("X").unwrap_or(d) }\n', "fallback")
        self.assertBlocked("crates/a/src/lib.rs", "fn f() { unsafe { g() } }\n", "SAFETY")
        self.assertPasses("crates/a/src/lib.rs",
                          "fn f() {\n    // SAFETY: g has no preconditions.\n"
                          "    unsafe { g() }\n}\n")

    def test_rust_file_over_the_line_limit_is_blocked(self):
        self.assertBlocked("crates/a/src/lib.rs", "fn f() {}\n" * 401, "line limit")
        self.assertPasses("crates/a/src/tests.rs", "fn t() {}\n" * 401)

    def test_console_bans_purple_glass_gradients_and_stray_colors(self):
        self.assertBlocked("console/src/App.css",
                           ".a { color: var(--x); border-color: #A78BFA; }\n", "purple")
        self.assertBlocked("console/src/App.tsx",
                           "<div class=\"backdrop-blur-md\"></div>\n", "glassmorphism")
        self.assertBlocked("console/src/App.tsx",
                           "<div class=\"bg-gradient-to-r\"></div>\n", "gradients")
        self.assertBlocked("console/src/App.css", ".a { color: #1B8FF2; }\n", "tokens.css")
        self.assertBlocked("console/src/App.ts", "// explains\nconst a = 1;\n", "comments")
        self.assertBlocked("console/index.html",
                           "<body style=\"color: #8B5CF6\"></body>\n", "purple")
        self.assertBlocked("console/src/icons/route.svg",
                           "<path fill=\"#14B8A6\"/>\n", "tokens.css")

    def test_tokens_file_may_hold_colors_but_never_purple(self):
        self.assertPasses("console/src/styles/tokens.css", ":root { --blue: #1B8FF2; }\n")
        self.assertBlocked("console/src/styles/tokens.css", ":root { --ai: #A78BFA; }\n", "purple")

    def test_docs_must_end_with_keywords(self):
        self.assertBlocked("Documentation/user/a.md", "# A\n\nText.\n", "Keywords")
        self.assertPasses("Documentation/user/a.md", "# A\n\nText." + DOC_END)

    def test_a_heading_inside_a_code_block_is_not_a_section(self):
        self.assertPasses("Documentation/user/a.md", "# A" + DOC_END + "\n```md\n## Example\n```\n")
        self.assertBlocked("Documentation/user/a.md",
                           "# A\n\n## Usage\n\n```md\n## Keywords\n```\n", "Keywords")

    def test_tutorials_open_with_covers_front_matter(self):
        body = "# Route a request\n\nText." + DOC_END
        self.assertBlocked("Documentation/user/tutorials/route.md", body, "covers:")
        self.assertPasses("Documentation/user/tutorials/route.md",
                          "---\ncovers: [session.create]\n---\n" + body)

    def test_copy_rules_apply_to_docs(self):
        self.assertBlocked("Documentation/user/a.md", "# A\n\nThe real answer." + DOC_END, "real")

    def test_duplicate_function_name_is_flagged_without_blocking(self):
        self.write("crates/a/src/route.rs", "pub fn pick_endpoint() {}\n")
        out = self.assertPasses("crates/b/src/lib.rs", "pub fn pick_endpoint() {}\n")
        context = json.loads(out)["hookSpecificOutput"]["additionalContext"]
        self.assertIn("crates/a/src/route.rs", context)

    def test_common_trait_names_are_not_flagged(self):
        self.write("crates/a/src/x.rs", "fn new() {}\n")
        self.assertEqual(self.assertPasses("crates/b/src/lib.rs", "fn new() {}\n"), "")

    def test_hook_files_and_legal_text_are_exempt(self):
        self.assertPasses(".claude/hooks/x.py", "DASH = '—'\n")
        self.assertPasses("LICENSE.md", "The real license.\n")


if __name__ == "__main__":
    unittest.main()
