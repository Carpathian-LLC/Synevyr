---
covers:
  - synevyr workspace list
  - synevyr workspace files
  - synevyr workspace read
  - synevyr workspace delete
  - synevyr workspace clear
  - synevyr ask
  - synevyr playbook save --tool
  - workspace.list
  - workspace.files
  - workspace.read
  - workspace.delete
  - workspace.clear
  - session.complete
---

# Workspaces

A workspace is a folder where models keep files and run the code they write. Ask "What are the first ten square numbers? Work it out in Python." and the model can write a script, run it, read what it printed and answer from that, rather than doing the sums in its head. The script stays in the workspace, so a later answer can run it again or change it.

Each playbook has a workspace of its own, and answers with no playbook share a general one. A model sees only the workspace of the playbook it's working in: never your other folders, never another playbook's files.

Code runs inside Synevyr, on a copy of Python that ships with it, not on any Python or shell on your machine. It has Python's standard library and nothing else: no network, no way to install packages, and no folder but its workspace. A run stops after 30 seconds unless the model asks for up to 120, and it can't use more than 512 MiB of memory. A file in a workspace holds at most 1 MiB, and a workspace holds at most 1,000 files and 100 MiB.

By the end of this tutorial you'll have had a model write and run a script, looked at what it left in the workspace, deleted a file, given a playbook its own workspace, and cleared it.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- A model that takes tools. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama.
- [Tools models call](tools.md), which explains the four tools this tutorial uses and their grades.

## The tools a model uses

Four built-in tools work in a workspace:

- `workspace.list` lists its files, with each one's size and when it last changed. It runs at G0, since it only reads.
- `workspace.read` reads a text file. It runs at G0.
- `workspace.write` writes a text file, making the folders its path names and replacing what the file held. It runs at G1, since it changes only a file on your machine.
- `code.run` runs Python code the model wrote, or a `.py` file in the workspace, and gives the model how the run ended, its exit code and what it printed. It runs at G1 too: the code can change files in the workspace and nothing outside it.

Calls at G1 run without asking you. Synevyr keeps no earlier copy of a file a model replaces, so if you'd rather approve each write or run, raise the tool to G2, as [Tools models call](tools.md) shows.

A model you ask with no playbook is offered all four. A model you ask with a playbook is offered the ones the playbook lists.

## In the app

### 1. Have a model write and run a script

Select **Chat**, pick a model, and ask `Write a Python script that prints the first ten square numbers, save it as squares.py, and run it.`

The reply shows a card for each call the model makes. The `workspace.write` card shows the path and every line of the script it wrote, and reads Done once the file is saved. The `code.run` card shows what it ran and reads Done once the run ends: select **Show Result** to see how it ended and what it printed. The answer goes on under the cards.

The first time a model runs code, Synevyr unpacks its copy of Python and prepares it, so that answer takes longer than the ones after it.

If a call couldn't run, its card says so, such as "Couldn't run code.run." followed by why. "The Python runtime isn't installed with this copy of Synevyr" means the copy of Python that ships with Synevyr is missing, and installing Synevyr again puts it back.

### 2. See what's in a workspace

Select **Workspaces** under **Library** in the sidebar. **All Workspaces** lists General first, the workspace answers with no playbook share, then each playbook's, with how many files it holds and their size, such as `1 file · 84 bytes`.

Select **General**. **General Files** lists `squares.py` with its size. Select it to read it: its text shows in a card of its own, and **Close** puts it away. A file that isn't text, such as an image, says so instead, and **Open Folder** shows it in your file manager.

Each file has a delete button beside it, which deletes that file at once. **Clear** empties the whole workspace: it asks first, and **Clear Workspace** confirms. What either deletes can't be brought back. A workspace with nothing in it reads "No files yet".

## In a terminal

The `synevyr` command does everything the Workspaces page does, and gives each playbook its own workspace too.

### 3. Have a model write and run a script

```console
$ synevyr ask --model ollama/llama3.2 "Write a Python script that prints the first ten square numbers, save it as squares.py, and run it."
I saved squares.py and ran it. It printed 1, 4, 9, 16, 25, 36, 49, 64, 81 and 100.
(ollama/llama3.2)
```

This calls `session.complete`. The model called `workspace.write` and then `code.run`, both at G1, so `ask` didn't stop to ask you. Your model's words will differ, and it decides whether to call a tool at all.

### 4. List the workspaces

```console
$ synevyr workspace list
PLAYBOOK                      FILES  BYTES  FOLDER
(no playbook)                 1      40     /Users/you/Library/Application Support/ai.Carpathian.Synevyr/workspaces/general
```

This calls `workspace.list`. The general workspace comes first, named `(no playbook)`, then a row for each playbook by name, the starters included. Those rows are left out here. FOLDER is where the workspace sits on your machine, so you can open it in your file manager. The folder itself appears the first time a model writes a file or runs code there.

A playbook's folder is named by a number, such as `playbook-3`, not by the playbook's name, since a name can hold characters a folder name can't. Rename the playbook and it keeps its workspace. Remove the playbook and its workspace goes too: Synevyr deletes the folder the next time it starts or lists the workspaces, and a playbook you later save under the same name starts with an empty one.

### 5. List one workspace's files

```console
$ synevyr workspace files
PATH        BYTES  CHANGED
squares.py  40     2026-12-08 14:05 UTC
```

This calls `workspace.files`. Leave out `--playbook` for the general workspace. Each file shows its path inside the workspace, its size, and when it last changed, in UTC. A file in a folder shows its whole path, such as `data/rows.csv`. A workspace with no files says `No files are in the general workspace.`

### 6. Read a file

```console
$ synevyr workspace read squares.py
for n in range(1, 11):
    print(n * n)
```

This calls `workspace.read`. It shows a file's text, up to 256 KiB. A longer file stops there, with a line saying how many bytes it holds in all. A file that isn't text, such as an image, says so instead:

```console
$ synevyr workspace read chart.png
chart.png holds 18204 bytes that aren't text, so they can't be shown here. Open its folder, from `synevyr workspace list`, to see it.
```

A path no file has says so, and the line under it tells you where to look:

```console
$ synevyr workspace read square.py
error: No file is at square.py in this workspace. List the files to see what's there.
Run `synevyr workspace files`, with the same --playbook, to see every file in it.
```

A path has to stay inside the workspace. One that climbs out, such as `../state.db`, or starts at the top of the disk, such as `/etc/hosts`, is refused before anything is read:

```console
$ synevyr workspace read ../state.db
error: The path climbs out with "..". Name a file inside the workspace.
```

### 7. Delete a file

```console
$ synevyr workspace delete squares.py
Deleted squares.py from the general workspace.
```

This calls `workspace.delete`. A folder the delete leaves empty goes with it. A deleted file can't be brought back.

### 8. Give a playbook its own workspace

Save a playbook that offers the four tools:

```console
$ synevyr playbook save --name Coder --description "Works things out in Python." --instructions "You work things out by writing Python and running it. Keep your scripts in the workspace so later answers can use them." --tool workspace.list --tool workspace.read --tool workspace.write --tool code.run
Saved Coder.
```

Ask with it:

```console
$ synevyr ask --playbook Coder --model ollama/llama3.2 "Save a script called dice.py that rolls two dice a thousand times and prints how often each total came up, then run it."
I saved dice.py and ran it. A total of 7 came up most often, 171 times out of 1,000.
(ollama/llama3.2)
```

The script went into Coder's workspace, not the general one. See it with `--playbook`:

```console
$ synevyr workspace files --playbook Coder
PATH     BYTES  CHANGED
dice.py  247    2026-12-08 14:12 UTC
```

`workspace read` and `workspace delete` take `--playbook` the same way. A name no playbook has says so:

```console
$ synevyr workspace files --playbook Poet
error: No playbook is called Poet. Pick one from the playbook list.
Run `synevyr playbook list` to see every playbook.
```

### 9. Clear a workspace

```console
$ synevyr workspace clear --playbook Coder
Delete every file in Coder's workspace? [y/N] y
Cleared Coder's workspace.
```

This asks first, then calls `workspace.clear`, which deletes every file and folder in Coder's workspace and leaves the general one as it was. What it deletes can't be brought back. Any answer but `y` or `yes` leaves the workspace as it was. Add `--yes` to clear it without asking, such as from a script. Leave out `--playbook` to clear the general workspace.

## For programs connected to Synevyr

Each command above is one call, so any program connected to Synevyr can do the same:

- `workspace.list` takes no params and returns `workspaces`: the general one first, then each playbook's by name. Each has `playbook`, which is `null` for the general one, `folder`, `files`, `bytes`, and `more`, which is `true` when the count stopped early, so the workspace holds more than it says.
- `workspace.files` takes `playbook`, left out for the general workspace, and returns `files`, sorted by path, each with `path`, `bytes` and `modified_at` in seconds since the Unix epoch, and `truncated`, which is `true` when files were left out. It lists at most 1,000.
- `workspace.read` takes `playbook` and `path`, and returns `path` as the file is named on disk, `bytes`, `text`, which is `null` for a file that isn't text, and `truncated`, which is `true` when `text` stops at 256 KiB before the file ends.
- `workspace.delete` takes `playbook` and `path`, and `workspace.clear` takes `playbook`. Each returns `null`.

A playbook no one saved is refused with `PLAYBOOK_NOT_FOUND` at `/playbook`. A path no file has is refused with `WORKSPACE_FILE_NOT_FOUND` at `/path`, and a path that leaves the workspace or names a folder with `INVALID_PARAMS` at `/path`.

## What to try next

- Ask Coder to read a CSV file you paste in, save it to the workspace, and work out the totals with a script, then ask again later to add a column, and watch it reuse the file.
- Raise `code.run` to G2 with `synevyr tool grade code.run G2`, and approve each run before it starts.

## Keywords

tutorial, workspaces, workspace, Workspaces page, All Workspaces, Open Folder, Clear Workspace, --yes, confirm before clearing, general workspace, playbook workspace, files, folder, run code, write code, Python, script, code.run, workspace.list, workspace.read, workspace.write, G1, standard library, no network, time limit, memory limit, file limits, synevyr workspace list, synevyr workspace files, synevyr workspace read, synevyr workspace delete, synevyr workspace clear, --playbook, workspace.files, workspace.delete, workspace.clear, PLAYBOOK_NOT_FOUND, WORKSPACE_FILE_NOT_FOUND, INVALID_PARAMS, path rules, not text, delete a file, clear a workspace, Python runtime missing, first run
