"""guard_bash.py: forbidden commands are refused and ordinary ones pass untouched."""
import unittest

import support
from guard_bash import refusal


class GuardBashTest(unittest.TestCase):
    def test_forbidden_commands_are_refused(self):
        for command in (
            "git add -A", "git -C repo commit -m x", "cd x && git stage file", "git rm a.rs",
            "git stash", "git reset --hard", "git clean -fd", "git checkout -- a.rs",
            "git restore a.rs",
            "git apply fix.patch", "git push --no-verify", "launchctl load x.plist",
            "sudo systemctl restart synevyr", "synevyr service install", "synevyrd start",
            "synevyr --home /tmp/s service install", "synevyr --home=/tmp/s stop",
            "docker compose up -d", "pkill synevyrd", "cargo fix", "cargo clippy --fix",
            "npm run build", "git checkout .", "git clean -d -f", "git clean --force",
            "env git commit -m x", "time git commit -m x", "git ls-files -m | xargs git add",
            "/usr/bin/git add .", "if true; then git add .; fi", "git checkout -f main",
            "git switch --discard-changes main", "bash -c 'git add -A'",
            "sh -c \"git commit -m x\"",
            "eval 'git commit -m x'", "{ git add .; }", "git revert HEAD", "git cherry-pick abc1",
            "git merge topic", "git am fix.patch", "git rebase main", "git reset -q --hard",
            "git checkout crates/a/src/lib.rs", "git checkout HEAD~1 crates/a/src/lib.rs",
            "git checkout HEAD .", "nice git add .", "timeout 10 git commit -m x",
            "find . -name x -exec git add {} +", "patch < fix.diff",
            "patch crates/a/src/lib.rs fix.diff",
        ):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))

    def test_shell_writes_to_checked_files_are_refused(self):
        for command in (
            "sed -i '' 's/a/b/' crates/a/src/lib.rs", "echo x > Documentation/a.md",
            "cat <<EOF > crates/a/src/lib.rs", "printf x >> Cargo.toml", "echo x | tee README.md",
            "cp /tmp/a.rs crates/a/src/lib.rs", "perl -pi -e 's/a/b/' x.py",
            "echo x &> crates/a/src/lib.rs", "echo x 1> README.md", "echo x 2> Documentation/a.md",
            "echo x | tee --append README.md", "git checkout HEAD -- crates/a/src/lib.rs",
            "echo {} > .claude/hooks/.state/verification.json", "echo x > console/index.html",
            "sed -e 's/a/b/' -i crates/a/src/lib.rs", "echo x > $PWD/crates/a/src/lib.rs",
            "cat > \"$CLAUDE_PROJECT_DIR/Documentation/agent/design/palette.md\" <<EOF",
            "sed -e 's/a/b/;s/c/d/' -i crates/a/src/lib.rs",
            "/usr/bin/sed -i s/a/b/ crates/a/src/lib.rs",
            "echo x > \"my dir/a.md\"",
        ):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))

    def test_ordinary_commands_pass(self):
        for command in (
            "git status --short", "git diff crates/", "git log --grep 'commit'", "git stash list",
            "grep -n 'git commit' Documentation/a.md", "cat crates/a/src/lib.rs",
            "cargo test -p protocol",
            "cargo xtask check", "python3 .claude/hooks/selftest.py 2>&1", "echo x > /tmp/out.md",
            "cargo run > target/out.json", "ls -la", "git apply --check fix.patch",
            "cargo test 2>/dev/null", "cargo test 2>&1 | tee target/test.log",
            "git checkout -b topic",
            "git checkout main", "git clean -n", "time cargo test", "env RUST_LOG=debug cargo test",
            "target/debug/synevyr daemon --home /tmp/s", "synevyr --home /tmp/s daemon",
            "synevyr ask 'how do I stop a service'", "synevyr --home /tmp/s ask start here",
            "git ls-files | xargs grep -n add", "ls .git/", "git merge-base HEAD main",
            "git log --merges", "git cherry -v", "git checkout feature/routing",
            "git show HEAD:crates/a/src/lib.rs", "sed -n 1,80p crates/a/src/lib.rs | grep -i route",
            "echo x > \"$TMPDIR/out.md\"", "bash -c 'cargo test'", "patch --dry-run -p1 < fix.diff",
            "perl -Mstrict -e 'print 1'",
            "perl -MList::Util=sum -le 'print sum(1, 2)' crates/a/src/lib.rs",
            "sed -n 's/ -i//p' crates/a/src/lib.rs",
        ):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_checkout_of_a_folder_or_after_an_option_is_refused(self):
        for command in ("git checkout HEAD crates", "git checkout main crates/",
                        "git checkout HEAD ./crates",
                        "git checkout -q -- crates/a/src/lib.rs",
                        "git checkout --ours crates/a/src/lib.rs",
                        "git checkout -- crates", "git checkout main -- crates"):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))

    def test_branch_work_with_checkout_passes(self):
        for command in ("git checkout -b topic main", "git checkout -q -b topic main",
                        "git checkout -B topic origin/main",
                        "git checkout --track origin/topic", "git checkout main; ls",
                        "git checkout main && ls",
                        "git checkout main 2>/dev/null", "git checkout main >/dev/null",
                        "git checkout -",
                        "git checkout --detach HEAD~2", "git checkout --orphan pages main",
                        "git checkout main\ncargo test"):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_a_git_global_option_does_not_take_the_subcommand_as_its_value(self):
        for command in ("git --no-pager log --grep add",
                        "git --no-pager log --oneline --grep commit",
                        "git -C repo log --grep merge"):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))
        self.assertIsNotNone(refusal("git --no-pager -C repo commit -m x"))

    def test_quoted_text_that_names_a_command_is_not_a_command(self):
        for command in ("python3 - <<'EOF'\ncases = [\n    \"git add -A\",\n"
                        "    \"synevyr service install\",\n]\nEOF",
                        "grep -rn -- --no-verify .claude/hooks",
                        "cat <<'EOF'\nnever pass --no-verify\nEOF"):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))
        self.assertIsNotNone(refusal("git -C repo push origin topic --no-verify"))
        self.assertIsNotNone(refusal("cargo publish --no-verify"))

    def test_quoted_text_comments_and_heredoc_text_are_not_commands(self):
        for command in ("grep -n \"x\\|cargo fix\" crates", "echo \"a > b.md\"",
                        "grep -n 'x > y.md' Documentation",
                        "cat > /tmp/notes.md <<'EOF'\ngit add -A\nEOF",
                        "cat <<-EOF > /tmp/notes.md\nRun `git add -A` to stage.\n\tEOF\nls",
                        "python3 -c \"import os; print('git add -A')\"", "ls # ; git add -A",
                        "echo \"say \\\"x; git add -A\\\"\""):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_text_a_shell_runs_is_still_a_command(self):
        for command in ("bash <<'EOF'\ngit add -A\nEOF", "cat <<'EOF' | sh\ngit commit -m x\nEOF",
                        "echo \"$(git add -A)\"", "bash -c 'cd x && git add -A'",
                        "cat <<'EOF' > crates/a/src/lib.rs\nfn f() {}\nEOF",
                        "cat <<'EOF' > /tmp/x.md\ntext\nEOF\ngit add -A",
                        "grep -n '<<EOF' x.md\ngit add -A",
                        "echo $((1<<x))\ngit add -A", "cat <<<EOF\ngit add -A",
                        "cat <<-EOF > /tmp/x.md\n\ttext\n\tEOF\ngit add -A", "echo a#b; git add -A",
                        "echo \\\"; git add -A"):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))

    def test_a_patch_check_on_a_later_line_does_not_cover_the_apply(self):
        self.assertIsNotNone(refusal("git apply fix.patch\ngit diff --stat"))

    def test_formatting_in_place_is_a_bulk_auto_fix(self):
        for command in ("cargo fmt", "cargo fmt --all", "cargo +nightly fmt", "cargo +nightly fix",
                        "rustfmt crates/a/src/lib.rs", "cargo fmt; echo --check"):
            with self.subTest(command=command):
                self.assertIn("Bulk auto-fixes", refusal(command))
        for command in ("cargo fmt --check", "cargo fmt -- --check", "cargo fmt --all -- --check",
                        "rustfmt --check crates/a/src/lib.rs"):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_an_in_place_edit_outside_the_repo_passes(self):
        for command in ("sed -i '' 's/a/b/' /tmp/x.md", "perl -pi -e 's/a/b/' /tmp/x.py",
                        "sed -i s/a/b/ target/out.json", "sed -i.bak 's/a/b/' \"$TMPDIR/x.md\""):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_an_in_place_edit_of_a_repo_file_or_an_unknown_target_is_refused(self):
        for command in ("sed -i s/a/b/ /tmp/x.md crates/a/src/lib.rs", "sed -i s/a/b/ \"$f\"",
                        "git ls-files | xargs sed -i s/a/b/",
                        "sed --in-place s/a/b/ crates/a/src/lib.rs",
                        "sed -i s/a/b/ \"$f\" > /dev/null"):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))

    def test_a_copy_or_move_into_the_repo_is_refused(self):
        for command in ("cp /tmp/draft 'crates/a/src/lib.rs'",
                        "cp /tmp/draft \"crates/a/src/lib.rs\"",
                        "cp /tmp/lib.rs crates/a/src/", "cp /tmp/lib.rs crates/a/src",
                        "mv crates/a/src/old.rs crates/b/src/"):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))

    def test_a_copy_out_of_the_repo_passes(self):
        for command in ("cp crates/a/src/lib.rs /tmp/", "cp crates/a/src/lib.rs target/",
                        "cp crates/a/src/lib.rs ~/keep/",
                        "cp -r crates /tmp/x", "cp crates/a/src/lib.rs \"$TMPDIR/\""):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_a_write_through_a_home_or_partly_quoted_path_is_refused(self):
        for command in ("echo x > ~/Development/Synevyr/README.md",
                        "echo x > \"$CLAUDE_PROJECT_DIR\"/crates/a/src/lib.rs",
                        "cp /tmp/x ~/Development/Synevyr/crates/a/src/lib.rs",
                        "echo x | tee \"$PWD\"/Documentation/a.md"):
            with self.subTest(command=command):
                self.assertIsNotNone(refusal(command))
        for command in ("echo x > \"$TMPDIR\"/out.md", "echo x > '/tmp/out.md'"):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_a_console_formatter_or_linter_in_write_mode_is_a_bulk_auto_fix(self):
        for command in ("npx prettier --write .", "cd console && npx prettier -w src",
                        "npx eslint . --fix", "cd console && eslint --fix src"):
            with self.subTest(command=command):
                self.assertIn("Bulk auto-fixes", refusal(command))
        for command in ("npx prettier --check .", "npx eslint . --max-warnings 0",
                        "npx eslint --fix-dry-run ."):
            with self.subTest(command=command):
                self.assertIsNone(refusal(command))

    def test_a_console_build_run_from_the_repo_root_is_refused(self):
        for command in ("npm --prefix console run build", "npm -C console run build",
                        "cd console && npx vite build", "npm run-script build"):
            with self.subTest(command=command):
                self.assertIn("npm run build", refusal(command))
        self.assertIsNone(refusal("npm --prefix console run test"))

    def test_a_refusal_never_points_to_a_command_that_is_refused(self):
        self.assertIsNotNone(refusal("mv crates/a/src/old.rs crates/a/src/new.rs"))
        self.assertNotRegex(refusal("git mv crates/a/src/old.rs crates/a/src/new.rs"), r"\bor mv\b")


class GuardBashHookTest(support.RepoCase):
    def test_hook_denies_with_reason(self):
        code, out, _ = self.run_hook(
            "guard_bash.py",
            {"tool_name": "Bash", "tool_input": {"command": "git commit -m x"}})
        self.assertEqual(code, 0)
        self.assertIn("Never commit", self.denied(out))

    def test_hook_is_silent_on_allowed_command_and_other_tools(self):
        allowed = self.run_hook(
            "guard_bash.py", {"tool_name": "Bash", "tool_input": {"command": "ls"}})
        self.assertEqual(allowed[1], "")
        other = self.run_hook("guard_bash.py", {"tool_name": "Read", "tool_input": {}})
        self.assertEqual(other[1], "")

    def test_payload_without_a_tool_is_ignored(self):
        code, out, _ = self.run_hook("guard_bash.py", {})
        self.assertEqual((code, out), (0, ""))


if __name__ == "__main__":
    unittest.main()
