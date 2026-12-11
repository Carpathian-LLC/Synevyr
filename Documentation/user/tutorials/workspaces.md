---
covers:
  - synevyr workspace create
  - synevyr workspace list
  - synevyr workspace rename
  - synevyr workspace remove
  - synevyr workspace files
  - synevyr workspace read
  - synevyr workspace delete
  - synevyr workspace clear
  - synevyr ask --workspace
  - workspace.create
  - workspace.list
  - workspace.rename
  - workspace.remove
  - workspace.files
  - workspace.read
  - workspace.delete
  - workspace.clear
  - workspace.save
  - workspace.make
  - workspace.move
  - session.complete
---

# Workspaces

A workspace is where everything for one of your projects lives. You make it, name it, and say what it's for. Synevyr gives it a folder laid out like a small code repository, and models save files and run the code they write there. Ask "What are the first ten square numbers? Work it out in Python." and the model can write a script, run it, read what it printed and answer from that, rather than doing the sums in its head. The script stays in the workspace, so a later answer can run it again or change it.

Every chat happens in a workspace, so you make one before your first chat. Until you have one, everything under **This Workspace** in the sidebar is grayed out, and the app shows a **Make a Workspace** page with a **New Workspace** button. The other pages still open. A model sees only the workspace you're chatting in: never your other folders, never another workspace's files. A workspace also keeps its own playbook copies, workflows and workspace memories. The Playbook Library, your skills and platform memories work in every workspace.

A new workspace holds three things:

- `README.md`, with the workspace's name as its title and your description under it, so a model that reads the folder knows what the project is.
- `files/`, for the project's files.
- `notes/`, for notes about it.

Code runs inside Synevyr, on a copy of Python that ships with it, not on any Python or shell on your machine. It has Python's standard library and nothing else: no network, no way to install packages, and no folder but its workspace. A run stops after 30 seconds unless the model asks for up to 120, and it can't use more than 512 MiB of memory. A file in a workspace holds at most 1 MiB, and a workspace holds at most 1,000 files and 100 MiB.

By the end of this tutorial you'll have made a workspace, had a model write and run a script in it, opened and edited its files in the app, deleted a file, renamed the workspace, cleared it and removed it.

You need:

- Synevyr open, with at least one provider connected. [The Synevyr app](desktop-app.md) walks through both, and [Your first answer through Synevyr](first-answer.md) does the same from a terminal.
- A model that takes tools. Most hosted models do, and so do many local ones, such as `llama3.2` in Ollama.
- [Tools models call](tools.md), which explains the four tools this tutorial uses and their grades.

## The tools a model uses

Four built-in tools work in the workspace you're chatting in:

- `workspace.list` lists its files, with each one's size and when it last changed. It runs at G0, since it only reads.
- `workspace.read` reads a text file. It runs at G0.
- `workspace.write` writes a text file, making the folders its path names and replacing what the file held. It runs at G1, since it changes only a file on your machine.
- `code.run` runs Python code the model wrote, or a `.py` file in the workspace, and gives the model how the run ended, its exit code and what it printed. It runs at G1 too: the code can change files in the workspace and nothing outside it.

Calls at G1 run without asking you. Synevyr keeps no earlier copy of a file a model replaces, so if you'd rather approve each write or run, raise the tool to G2, as [Tools models call](tools.md) shows.

A model you ask with no playbook is offered all four. A model you ask with a playbook is offered the ones the playbook lists.

## In the app

### 1. Make a workspace

The workspace switcher sits at the top of the sidebar, under the logo. Until you make a workspace it reads **No workspace**, and Chat asks you to make one before it shows the message box.

Select the switcher, then **New Workspace**. Type a name, such as `Squares`, and, if you like, a description, such as `Python sums and scripts.`, then select **Create Workspace**. The switcher now reads Squares, and that's the workspace your chats use. Synevyr remembers it, so it's still chosen the next time you open the app.

Make a second workspace the same way and the switcher lists both. Select one to switch to it. The one you're in has a check beside it.

### 2. Have a model write and run a script

Select **Chat**, pick a model, and ask `Write a Python script that prints the first ten square numbers, save it as squares.py, and run it.`

The reply shows a card for each call the model makes. The `workspace.write` card shows the path and every line of the script it wrote, and reads Done once the file is saved. The `code.run` card shows what it ran and reads Done once the run ends: select **Show Result** to see how it ended and what it printed. The answer goes on under the cards.

The first time a model runs code, Synevyr unpacks its copy of Python and prepares it, so that answer takes longer than the ones after it.

If a call couldn't run, its card says so, such as "Couldn't run code.run." followed by why. "The Python runtime isn't installed with this copy of Synevyr" means the copy of Python that ships with Synevyr is missing, and installing Synevyr again puts it back.

### 3. Open and edit files in the app

Select **Files** under **This Workspace** in the sidebar. The left card, named for the workspace, shows its folders and files as a tree: `README.md`, `files/`, `notes/`, and `squares.py` from step 2. Select a folder to open or close it, and select a file to open it on the right.

The right card shows the file's path and an editor with its text. Change a line, and the card reads `Not saved` beside the size. Choose **Save**, or press Cmd+S on a Mac or Ctrl+S on Windows and Linux. A file that isn't text, such as an image, says it can't be edited here, and a file too big to edit shows only its start.

Above the tree:

- **New File** asks for a **File name**, such as `notes/plan.md`, and **Make File** makes it empty, with any folders it needs. The name starts with the folder you have selected, so the file goes there unless you change it.
- **New Folder** makes a folder the same way, with **Make Folder**.
- **Clear** empties the workspace and lays it out again as it was when you made it, with a new `README.md`. It asks first, and **Clear Workspace** confirms.

With a file or folder selected, **Rename** gives it a new name or moves it to another folder, such as `files/squares.py`, and **Delete** removes it. Delete asks first, and **Delete squares.py** confirms. A name already in use is refused, so nothing is overwritten.

**Overview** under **This Workspace** shows the workspace's description, with **Rename**, **Open Folder**, which shows the folder in your file manager, and **Delete**. Delete removes the workspace, its folder, its playbook copies, workflows, workspace memories and runs. A run still going or waiting on you stops first. It asks first, and **Delete Workspace and Files** confirms. You can also delete the workspace you're in from the switcher at the top of the sidebar: open it and choose **Delete Workspace**. What any of these deletes can't be brought back.

## In a terminal

The `synevyr` command does everything the Workspaces page does. Each command names a workspace by its id, the number `synevyr workspace list` shows.

### 4. Make a workspace

```console
$ synevyr workspace create Squares --description "Python sums and scripts."
Made workspace 1, Squares, in /Users/you/Library/Application Support/ai.Carpathian.Synevyr/workspaces/1.
```

This calls `workspace.create`. The folder is named by the workspace's id, not its name, since a name can hold characters a folder name can't. A name another workspace has is refused:

```console
$ synevyr workspace create Squares
error: A workspace called Squares already exists. Choose another name.
Run `synevyr workspace list` to see the names in use.
```

### 5. List the workspaces

```console
$ synevyr workspace list
ID  NAME     FILES  BYTES  FOLDER
1   Squares  1      107    /Users/you/Library/Application Support/ai.Carpathian.Synevyr/workspaces/1
```

This calls `workspace.list`. Workspaces are listed by name. FOLDER is where each sits on your machine, so you can open it in your file manager. With none made yet, it says "No workspaces yet. Make one with `synevyr workspace create`."

### 6. Have a model write and run a script

```console
$ synevyr ask --workspace 1 --model ollama/llama3.2 "Write a Python script that prints the first ten square numbers, save it as squares.py, and run it."
I saved squares.py and ran it. It printed 1, 4, 9, 16, 25, 36, 49, 64, 81 and 100.
(ollama/llama3.2)
```

This calls `session.complete` in workspace 1. The model called `workspace.write` and then `code.run`, both at G1, so `ask` didn't stop to ask you. Your model's words will differ, and it decides whether to call a tool at all. `--workspace`, or `-w`, is required. An id no workspace has says so:

```console
$ synevyr ask --workspace 9 "Hello"
error: No workspace has the id 9. Pick one from the list, or create one.
Run `synevyr workspace list` to see every workspace and its id, or make one with `synevyr workspace create <name>`.
```

### 7. List a workspace's files

```console
$ synevyr workspace files 1
PATH        BYTES  CHANGED
README.md   107    2026-12-10 14:02 UTC
squares.py  40     2026-12-10 14:05 UTC
```

This calls `workspace.files`. Each file shows its path inside the workspace, its size, and when it last changed, in UTC. A file in a folder shows its whole path, such as `files/rows.csv`. The empty `files/` and `notes/` folders aren't listed. A workspace with no files says `No files are in workspace 1.`

### 8. Read a file

```console
$ synevyr workspace read 1 squares.py
for n in range(1, 11):
    print(n * n)
```

This calls `workspace.read`. It shows a file's text, up to 256 KiB. A longer file stops there, with a line saying how many bytes it holds in all. A file that isn't text, such as an image, says so instead:

```console
$ synevyr workspace read 1 chart.png
chart.png holds 18204 bytes that aren't text, so they can't be shown here. Open its folder, from `synevyr workspace list`, to see it.
```

A path no file has says so, and the line under it tells you where to look:

```console
$ synevyr workspace read 1 square.py
error: No file is at square.py in this workspace. List the files to see what's there.
Run `synevyr workspace files <workspace>` to see every file in it.
```

A path has to stay inside the workspace. One that climbs out, such as `../state.db`, or starts at the top of the disk, such as `/etc/hosts`, is refused before anything is read:

```console
$ synevyr workspace read 1 ../state.db
error: The path climbs out with "..". Name a file inside the workspace.
```

### 9. Delete a file

```console
$ synevyr workspace delete 1 squares.py
Deleted squares.py from workspace 1.
```

This calls `workspace.delete`. A folder the delete leaves empty goes with it. A deleted file can't be brought back.

### 10. Rename a workspace

```console
$ synevyr workspace rename 1 Arithmetic
Renamed workspace 1 to Arithmetic.
```

This calls `workspace.rename`. The workspace keeps its id, its folder and its files, and the title of its `README.md` changes to the new name, unless you've edited that line.

### 11. Clear a workspace

```console
$ synevyr workspace clear 1
Delete every file in workspace 1? [y/N] y
Cleared workspace 1.
```

This asks first, then calls `workspace.clear`, which deletes every file and folder in the workspace and lays it out again as it was when you made it: `README.md`, `files/` and `notes/`. Other workspaces stay as they were. Any answer but `y` or `yes` leaves the workspace as it was. Add `--yes` to clear it without asking, such as from a script.

### 12. Remove a workspace

```console
$ synevyr workspace remove 1
Remove workspace 1 and delete every file in it? [y/N] y
Removed workspace 1 and deleted its folder.
```

This asks first, then calls `workspace.remove`, which deletes the workspace, its folder and its finished runs. What it deletes can't be brought back. Add `--yes` to remove it without asking. A run still going keeps going, but it can't use the folder after that, and neither can a chat.

## For programs connected to Synevyr

Each command above is one call, so any program connected to Synevyr can do the same:

- `workspace.create` takes `name` and an optional `description`, and returns the new workspace.
- `workspace.list` takes no params and returns `workspaces`, by name. Each has `id`, `name`, `description`, `folder`, `files`, `bytes`, and `more`, which is `true` when the count stopped early, so the workspace holds more than it says.
- `workspace.rename` takes `workspace`, the id, and `name`. `workspace.remove` takes `workspace`. Each returns `null`.
- `workspace.files` takes `workspace` and returns `files`, sorted by path, each with `path`, `bytes` and `modified_at` in seconds since the Unix epoch, and `truncated`, which is `true` when files were left out. It lists at most 1,000.
- `workspace.read` takes `workspace` and `path`, and returns `path` as the file is named on disk, `bytes`, `text`, which is `null` for a file that isn't text, and `truncated`, which is `true` when `text` stops at 256 KiB before the file ends.
- `workspace.delete` takes `workspace` and `path`, and `workspace.clear` takes `workspace`. Each returns `null`.
- `workspace.save` takes `workspace`, `path` and `text`, and writes the file, making it and the folders above it when they aren't there yet. `workspace.make` takes `workspace`, `path` and `folder`, `true` for a folder, and makes it empty, refusing a path already in use. `workspace.move` takes `workspace`, `path` and `to`, and moves or renames a file or folder, refusing a `to` already in use. Each returns the path it saved, made or moved to.
- `session.complete` takes `workspace` too. Leaving it out is refused with `INVALID_PARAMS` at `/workspace`.

An id no workspace has is refused with `WORKSPACE_NOT_FOUND` at `/workspace`, and a name another workspace has with `WORKSPACE_EXISTS` at `/name`. A path no file has is refused with `WORKSPACE_FILE_NOT_FOUND` at `/path`, and a path that leaves the workspace or names a folder with `INVALID_PARAMS` at `/path`.

## What to try next

- Paste a CSV file into a chat, ask the model to save it under `files/` and work out the totals with a script, then ask again later to add a column, and watch it reuse the file.
- Raise `code.run` to G2 with `synevyr tool grade code.run G2`, and approve each run before it starts.

## Keywords

tutorial, workspaces, workspace, project, workspace switcher, New Workspace, Create Workspace, Workspaces page, All Workspaces, Current, Rename, Open Folder, Remove, Clear Workspace, Remove and Delete Files, --yes, confirm before clearing, README.md, files folder, notes folder, repository layout, run code, write code, Python, script, code.run, workspace.list, workspace.read, workspace.write, G1, standard library, no network, time limit, memory limit, file limits, synevyr workspace create, synevyr workspace list, synevyr workspace rename, synevyr workspace remove, synevyr workspace files, synevyr workspace read, synevyr workspace delete, synevyr workspace clear, synevyr ask --workspace, workspace.create, workspace.rename, workspace.remove, workspace.files, workspace.delete, workspace.clear, WORKSPACE_NOT_FOUND, WORKSPACE_EXISTS, WORKSPACE_FILE_NOT_FOUND, INVALID_PARAMS, path rules, not text, delete a file, clear a workspace, remove a workspace, Python runtime missing, first run, Files page, file tree, editor, Not saved, Save, Cmd+S, Ctrl+S, New File, Make File, New Folder, Make Folder, Rename a file, move a file, Delete a file, Overview, workspace.save, workspace.make, workspace.move
