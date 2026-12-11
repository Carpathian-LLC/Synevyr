//! What each of the first ten built-in tools does, in the words a model reads to decide when to
//! call it. Each family's tools carry their own.

pub(super) const CODE_RUN: &str = "Runs Python 3.15 in the workspace, a folder of files kept \
    between answers, and returns how it ended, its exit code and what it printed. Give `code` to \
    run source text, or `path` to run a .py file in the workspace. The code sees the workspace \
    as /, where relative paths start too. It has the standard library and nothing else: no \
    network and no way to install packages. A run stops after `timeout_seconds`, 30 unless \
    given and at most 120, and can't grow past 512 MiB of memory.";

pub(super) const COMMAND_RUN: &str = "Runs a program installed on this computer, such as \
    nmap, dig or curl, in the workspace folder, and returns how it ended, its exit code and what \
    it printed. It can reach the network. Give `program` and its `args` as a list. No shell \
    runs it, so pipes, redirects and wildcards don't work. It stops after `timeout_seconds`, \
    60 unless given and at most 600.";

pub(super) const MATH_CALCULATE: &str = "Works out an arithmetic expression and returns the \
    number. Use it rather than working sums out yourself. Supports + - * / % ^ and parentheses, \
    the functions sqrt, abs, round, floor, ceil, ln, log10, exp, sin, cos and tan (in radians), \
    and the constants pi and e.";

pub(super) const MEMORY_SEARCH: &str = "Searches the memories a person kept for this workspace \
    and for every answer, including older ones the system message leaves out. Returns the kept \
    memories that hold any of the words, the best matches first.";

pub(super) const MEMORY_SUGGEST: &str = "Suggests one short fact worth remembering in later \
    answers in this workspace, such as who the reader is or which tools the team runs. A person \
    decides whether to keep it; until then no answer sees it. Never suggest secrets or \
    passwords.";

pub(super) const RUNS_READ_OUTPUT: &str = "Reads what a run of a Synevyr playbook produced: its \
    status, and each step's name, status and output. Give `step` for one step's alone; steps \
    count from 0.";

pub(super) const TIME_NOW: &str = "The current date and time: `utc` as RFC 3339 text, \
    `unix_seconds` since the Unix epoch, `local` as RFC 3339 text in the computer's time zone, \
    and `zone`, that zone's IANA name such as Europe/Kyiv, or null when it has none. Takes no \
    arguments.";

pub(super) const WEB_FETCH: &str = "Fetches a web page over http or https and returns its \
    readable text, with its title, the address it ended at after redirects, and its content \
    type. Addresses on this machine or a private network are refused.";

pub(super) const WORKSPACE_LIST: &str = "Lists the files in the workspace, a folder of files \
    kept between answers, with each one's path, size in bytes and when it last changed. Takes \
    no arguments.";

pub(super) const WORKSPACE_READ: &str = "Reads a text file in the workspace by its path, such \
    as notes/plan.md. Text past 100,000 characters is cut short.";

pub(super) const WORKSPACE_WRITE: &str = "Writes text to a file in the workspace by its path, \
    such as notes/plan.md, making the folders the path names and replacing what the file held. \
    A file holds at most 1 MiB, and the workspace at most 1,000 files and 100 MiB.";
