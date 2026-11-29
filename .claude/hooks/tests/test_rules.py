"""rules.py: the purple detector and the copy rules every file and reply is held to."""
import unittest

import support  # noqa: F401
import rules


class PurpleTest(unittest.TestCase):
    def test_purples_and_violets_are_purple(self):
        for token in ("#A78BFA", "#8B5CF6", "#D946EF", "#a7f", "#7C3AEDFF",
                      "rgb(167, 139, 250)", "hsl(270 80% 60%)"):
            with self.subTest(token=token):
                self.assertTrue(rules.is_purple(token))

    def test_brand_pink_blue_navy_and_grays_are_not_purple(self):
        for token in ("#F11C6B", "#C7124F", "#F9A8D4", "#1B8FF2", "#4DB6F7", "#6366F1",
                      "#111827", "#0c121e", "#808080", "#ededed", "#22c55e", "#ef4444"):
            with self.subTest(token=token):
                self.assertFalse(rules.is_purple(token))

    def test_modern_css_color_syntax_is_judged_by_hue(self):
        for token in ("rgb(167 139 250)", "rgb(167 139 250 / 50%)", "oklch(62.7% 0.265 303.9)",
                      "oklch(0.606 0.25 292.7)"):
            with self.subTest(token=token):
                self.assertEqual(len(rules.purple_hits(f"--a: {token};")), 1)
        self.assertEqual(rules.purple_hits("--a: oklch(70.4% 0.14 182.5);"), [])

    def test_a_gray_written_in_hsl_is_not_purple(self):
        self.assertFalse(rules.is_purple("hsl(270, 4%, 50%)"))

    def test_purple_color_keywords_are_purple(self):
        for line in ("color: rebeccapurple;", "--x: Orchid;", "fill: indigo"):
            with self.subTest(line=line):
                self.assertEqual(len(rules.purple_hits(line)), 1)
        self.assertEqual(rules.purple_hits("color: teal; background: slateblue;"), [])

    def test_unparsable_literal_is_not_purple(self):
        self.assertFalse(rules.is_purple("rgb(x)"))

    def test_purple_hits_reports_literals_and_utility_classes(self):
        text = ("a { color: #A78BFA; }\n<div class='bg-violet-600'>\n<p class='text-ai'>\n"
                "b { color: #1B8FF2; }")
        self.assertEqual([n for n, _ in rules.purple_hits(text)], [1, 2, 3])


class CopyTest(unittest.TestCase):
    def rules_hit(self, path, text):
        return [rule for rule, _ in rules.copy_violations(path, text)]

    def test_clean_prose_passes(self):
        self.assertEqual(
            self.rules_hit("Documentation/a.md", "The daemon routes each request.\n"), [])

    def test_em_dash_is_caught_in_code_as_well_as_prose(self):
        self.assertTrue(
            self.rules_hit("crates/a/src/lib.rs", f"let x = 1; // a {rules.EM_DASH} b\n"))

    def test_banned_word_in_markdown_prose_is_caught(self):
        hits = self.rules_hit("Documentation/a.md", "This is the real fix.\n")
        self.assertTrue(any("real" in r for r in hits))

    def test_banned_word_in_quotes_backticks_or_fences_is_allowed(self):
        text = 'Never write "actually".\nThe word `real` is banned.\n```\nlet real = 1;\n```\n'
        self.assertEqual(self.rules_hit("Documentation/a.md", text), [])

    def test_rust_doc_comment_is_prose_and_code_is_not(self):
        self.assertTrue(self.rules_hit("crates/a/src/lib.rs", "/// The real route.\nfn f() {}\n"))
        self.assertEqual(self.rules_hit("crates/a/src/lib.rs", "let real_count = 1;\n"), [])

    def test_british_spelling_and_marketing_speak_are_caught(self):
        self.assertTrue(self.rules_hit("Documentation/a.md", "The organisation of routes.\n"))
        self.assertTrue(self.rules_hit("Documentation/a.md", "A seamless setup.\n"))

    def test_emoji_is_caught(self):
        self.assertTrue(self.rules_hit("Documentation/a.md", "Ready \U0001F680\n"))

    def test_flag_and_clock_emojis_are_caught_and_key_symbols_are_not(self):
        for text in ("Shipped \U0001F1FA\U0001F1F8\n", "Wait ⏳\n", "Alarm ⏰\n"):
            with self.subTest(text=text):
                self.assertTrue(self.rules_hit("Documentation/a.md", text))
        self.assertEqual(self.rules_hit("Documentation/a.md", "Press ⌘K or ⏎.\n"), [])


if __name__ == "__main__":
    unittest.main()
