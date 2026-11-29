#!/usr/bin/env python3
"""PreToolUse on Bash. Refuses the commands the rules of engagement forbid and the shell writes that
would slip past the write hooks.

Each pattern anchors to a command position (line start or after a separator), so the same word
inside a path, a grep pattern or a commit message being read back is never mistaken for it. The
patterns run on code_view(), where quoted text, comments and heredoc text the shell never runs
can no longer look like a command.
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import as_dict, as_text, deny, read_payload  # noqa: E402

# Programs that run their text argument or their input as shell commands.
SHELL_NAME = r"(?:(?:ba|z|da|k)?sh|eval)"
# A command position, then any assignments, wrappers that run the next word as a command, and a
# directory, so `env git add`, `bash -c 'git add'` and `/usr/bin/git add` are all `git add`.
HEAD = (r"(?:^|[;&|(`{\n]|&&|\|\||\$\(|\s-exec(?:dir)?\s)\s*"
        r"(?:(?:\w+=\S*|sudo|env|time|nice|nohup|exec|command|xargs|then|do|else|"
        r"timeout(?:\s+-\S+)*\s+\d\S*|" + SHELL_NAME + r")"
        r"\s+(?:-\S+\s+)*['\"]?)*(?:\S*/)?")

# A shell that runs a quoted argument or its input as commands, so that text stays code.
SHELL = r"(?:^|[\s/;&|(])" + SHELL_NAME
RUNS_QUOTED = re.compile(SHELL + r"(?:\s+-\S+)*\s*$")
RUNS_INPUT = re.compile(SHELL + r"(?:\s|$)")
HEREDOC = re.compile(r"<<(-?)[ \t]*(['\"]?)([A-Za-z_][\w.-]*)\2")
# Inside quotes these would read as word breaks, separators or redirects.
INERT = re.compile(r"[\s;&|<>()`]")
# Only these global options take the next word as their value, so `--no-pager log` stays `log`.
GIT = HEAD + r"git(?:\s+(?:-[Cc]|--(?:git-dir|work-tree|namespace))\s+\S+|\s+-{1,2}\S+)*\s+"

# Files the write hooks check, so a shell write to one would skip them. Hook state is not
# outside: a shell write there would forge the verification and review stamps. A path may start
# with a variable or ~, quoted or not, since `"$PWD"/crates/...` and `~/...` can be the repo.
CHECKED = r"[\w./${}~'\"-]+\.(?:rs|toml|md|py|ts|tsx|js|jsx|css|html|svg|json|ya?ml|sh)"
OUTSIDE = r"['\"]?(?:/tmp/|/private/tmp/|/var/folders/|/dev/|target/|\$\{?TMPDIR\b)"

# Two positional words after checkout are a tree-ish and a path, which overwrites the path. The
# options that name a new branch take it as their value, so they end the match instead.
WORD = r"(?!\d*[<>])[^-\s;&|<>][^\s;&|<>]*"
CHECKOUT = (r"checkout(?:[ \t]+(?!-[bB]\b|--orphan\b)-\S+)*[ \t]+(?:--(?:\s|$)|\.(?:\s|$)|"
            r"['\"]?" + CHECKED + r"\b|" + WORD + r"[ \t]+(?:--[ \t]+)?" + WORD + r")")
# An in-place flag, alone or bundled as in `-pi`. Perl's -M and -m take a module name, which
# may hold an i.
IN_PLACE = r"-(?:[A-LN-Za-ln-z]*i|-in-place)"
# A formatter without --check rewrites every file it formats.
UNCHECKED = r"\b(?![^;&|\n]*--check\b)"

RULES = [
    (re.compile(GIT + r"(?:add|stage)(?:\s|$)"),
     "Never stage. Leave changes unstaged and tell the user what to commit."),
    (re.compile(GIT + r"(?:commit|revert|cherry-pick|merge|am|rebase)(?:\s|$)"),
     "Never commit, and never run revert, cherry-pick, merge, am or rebase, which commit too. "
     "Read-only git only. Tell the user what to commit and stop."),
    (re.compile(GIT + r"(?:rm|mv)(?:\s|$)"),
     "git rm and git mv stage the change. Delete with rm, or Write the file at its new path and "
     "rm the old one, and leave the result unstaged."),
    (re.compile(GIT + r"stash(?!\s+(?:list|show)\b)(?:\s|$)"),
     "git stash sweeps up uncommitted work that may not be yours. "
     "Read a file at HEAD with git show."),
    (re.compile(GIT + r"(?:reset\s+(?:-\S+\s+)*--hard|clean[^;&|\n]*?\s(?:-\w*f\w*|--force)\b|"
                      r"restore\s|" + CHECKOUT +
                      r"|(?:checkout|switch)\s+(?:-f|--force|--discard-changes)\b)"),
     "That discards uncommitted work. Say what you would discard and let the user decide."),
    (re.compile(GIT + r"apply(?![^;&|\n]*--(?:check|stat|numstat|summary))|"
                + HEAD + r"patch\b(?![^;&|\n]*--dry-run)"),
     "Applying a patch edits files no write hook sees. Make the change with Edit or Write."),
    (re.compile(HEAD + r"(?:git|cargo)\b[^;&|\n]*\s--no-verify\b"),
     "Never skip verification. Fix what the check reports."),
    (re.compile(HEAD + r"(?:systemctl|service|launchctl)\s+"
                r"(?:start|stop|restart|reload|kill|load|unload|bootstrap|bootout|"
                r"enable|disable)\b"),
     "Never start, stop or restart a service. Say a restart is needed and why, then wait."),
    # A foreground `synevyr daemon` on a temp home is how a change is seen working; a system
    # service is not, because it outlives the session and runs as the user's real install.
    # Global options such as `--home x` may come before the subcommand.
    (re.compile(HEAD + r"synevyrd?(?:\s+--?[\w-]+(?:[= ](?!-)\S+)?)*?"
                r"\s+(?:service\s+\w+|start\b|stop\b|restart\b)"),
     "Never install, start or stop Synevyr as a service. Run `synevyr daemon --home <temp>` in "
     "the foreground instead."),
    (re.compile(HEAD + r"docker(?:\s+compose)?(?:\s+-\S+)*\s+"
                r"(?:up|down|restart|stop|start|kill|rm)\b"),
     "Never bring a container up or down. Say what needs restarting and why, then wait."),
    (re.compile(HEAD + r"(?:pkill|killall)\b"),
     "Never kill processes by name. Say what needs stopping and why, then wait."),
    (re.compile(HEAD + r"(?:cargo\s+(?:\+\S+\s+)?(?:fix\b|clippy\b[^;&|\n]*--fix\b|fmt"
                + UNCHECKED + r")|rustfmt" + UNCHECKED + r"|(?:npx\s+)?(?:prettier\b[^;&|\n]*\s"
                r"(?:--write|-w)\b|eslint\b[^;&|\n]*\s--fix(?![\w-])))"),
     "Bulk auto-fixes rewrite files unread. Fix each finding with Edit so the hooks see it."),
    # npm options such as `--prefix console` may come before `run`.
    (re.compile(HEAD + r"(?:npm(?:\s+-{1,2}[\w-]+(?:[= ](?!run\b)[^-\s;&|]\S*)?)*\s+"
                r"run(?:-script)?\s+build\b|(?:npx\s+)?vite\s+build\b)"),
     "Never npm run build. Close a console change with cargo xtask check."),
]

SHELL_WRITES = [
    # The in-place flag may follow the expression, as in `sed -e 's/a/b/' -i file`. An edit passes
    # only when it names an outside target and no checked repo file, so `sed -i ... "$f"` is
    # refused.
    re.compile(HEAD + rf"(?:sed|perl|ruby)(?=[^;&|\n]*\s{IN_PLACE})"
               rf"(?:(?=[^;&|\n]*\s['\"]?(?!{OUTSIDE}){CHECKED}\b)"
               rf"|(?![^;&|\n]*(?<![<>])\s['\"]?{OUTSIDE}))"),
    # Any redirect, `&>` and `2>` included: `>&1` names no file, and /dev/ is outside.
    re.compile(rf">>?\|?\s*['\"]?(?!{OUTSIDE}){CHECKED}\b"),
    re.compile(rf"\btee\s+(?:-\S+\s+)*['\"]?(?!{OUTSIDE}){CHECKED}\b"),
    re.compile(rf"\b(?:cp|mv|install)\s+(?:-\S+\s+)*\S+\s+['\"]?(?!{OUTSIDE}){CHECKED}"
               rf"['\"]?\s*(?:$|[;&|\n])"),
    # A checked file copied into a repo folder keeps its name there.
    re.compile(rf"\b(?:cp|mv|install)\s[^;&|\n]*?{CHECKED}['\"]?\s+(?:[^;&|\n]*\s)?['\"]?"
               rf"(?!{OUTSIDE})"
               rf"[\w./${{}}-]+['\"]?\s*(?:$|[;&|\n])"),
]
SHELL_WRITE_REASON = (
    "That writes a source, doc or config file through the shell, where no write hook checks it. "
    "Make the change with Edit or Write. Scratch output belongs in the scratchpad or target/."
)


def _heredoc_bodies(command, at, pending):
    """(the bodies of the pending heredocs, which start at `at`; where the command resumes)."""
    bodies = []
    for dash, word in pending:
        lines = []
        while at < len(command):
            end = command.find("\n", at)
            end = len(command) if end < 0 else end
            line, at = command[at:end], end + 1
            if (line.lstrip("\t") if dash else line) == word:
                break
            lines.append(line)
        bodies.append("\n".join(lines))
    return "\n".join(bodies), at


def code_view(command):
    """The command as the shell runs it. Comments and the bodies of heredocs fed to anything but
    a shell are dropped, and quoted text loses its spaces and operators, so no word inside it
    reads as a command, a separator or a redirect. Text a shell runs stays code: a quoted
    argument of `bash -c` or `eval`, a `$(...)` inside double quotes, a heredoc fed to `sh`."""
    out, pending, at, quote, keep = [], [], 0, None, False

    def line():
        return "".join(out).rsplit("\n", 1)[-1]

    while at < len(command):
        ch = command[at]
        found = HEREDOC.match(command, at) if ch == "<" and not quote else None
        if quote:
            if ch == quote:
                quote = None
            elif quote == '"' and (ch == "`" or command.startswith("$(", at)):
                keep = True
            elif quote == '"' and ch == "\\":
                ch = command[at:at + 2]
            if quote and not keep:
                ch = INERT.sub("_", ch)
        elif ch == "\\":
            ch = command[at:at + 2]
        elif ch in "'\"":
            # The wrapper sits just before the quote, so the tail of the output is enough.
            quote, keep = ch, bool(RUNS_QUOTED.search("".join(out[-200:])))
        elif ch == "#" and (out[-1][-1:] if out else "") in (
                "", " ", "\t", "\n", ";", "&", "|", "("):
            end = command.find("\n", at)
            at = len(command) if end < 0 else end
            continue
        elif command.startswith("<<<", at):
            ch = "<<<"
        elif found and line().count("((") <= line().count("))"):
            pending.append((found.group(1), found.group(3)))
            ch = found.group(0)
        elif ch == "\n" and pending:
            runs = RUNS_INPUT.search(line())
            body, at = _heredoc_bodies(command, at + 1, pending)
            out.append("\n" + (code_view(body) + "\n" if runs else ""))
            pending = []
            continue
        out.append(ch)
        at += len(ch)
    return "".join(out)


def refusal(command):
    command = code_view(command)
    for pattern, reason in RULES:
        if pattern.search(command):
            return reason
    if any(p.search(command) for p in SHELL_WRITES):
        return SHELL_WRITE_REASON
    return None


def main():
    payload = read_payload(sys.stdin)
    if payload.get("tool_name") != "Bash":
        return 0
    reason = refusal(as_text(as_dict(payload.get("tool_input")).get("command")))
    return deny(reason) if reason else 0


if __name__ == "__main__":
    sys.exit(main())
