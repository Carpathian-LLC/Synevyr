---
covers:
  - synevyr integration add
  - synevyr integration list
  - synevyr integration refresh
  - synevyr integration remove
  - synevyr tool list
  - synevyr tool grade
  - synevyr ask
  - integration.list
  - integration.add
  - integration.progress
  - integration.refresh
  - integration.remove
  - tool.list
  - tool.grade
---

# Integrations

An integration is an MCP server you connect, so models can call its tools alongside Synevyr's own. MCP, the Model Context Protocol, is how a tool describes itself to a model: a server for your notes folder, your issue tracker or your company's search says which tools it has, and Synevyr offers them to the models you ask. Connect a notes server as `notes`, and a model asked "What did I write about the budget?" can call `notes.search`, once you approve.

A server runs one of two ways:

- On your machine, as a program Synevyr starts, such as `npx -y notes-server /Users/you/Notes`. Synevyr talks to it over the program's standard input and output.
- Somewhere else, at an address such as `https://tools.example.com/mcp`, often with a key.

Every tool from an integration starts at G3, so each call waits for you until you lower its grade or put it on Auto. Only you know what a server's tools do, so Synevyr doesn't guess.

By the end of this tutorial you'll have connected a server on your machine and one at an address, approved a model's call to one of their tools, lowered a grade, refreshed a server's tools and removed an integration: in the app first, then from a terminal.

You need:

- Synevyr running, with at least one provider connected and a model that takes tools. [Your first answer through Synevyr](first-answer.md) and [Tools models call](tools.md) walk through both.
- A workspace to chat in. The examples use workspace 1, and [Workspaces](workspaces.md) shows how to make one.
- An MCP server: a program you can run, or an address and maybe a key. The server's own documentation gives you the command or the address. The names `notes-server` and `tools.example.com` below stand in for yours, and so do the tools they list.

Your server needs to speak a version of MCP that Synevyr speaks. Each version is named by a date, and Synevyr speaks five: 2026-07-28, 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05. You don't pick one. Synevyr asks for the newest, and a server that turns it down and lists the versions it speaks is asked again at the newest one on both lists. A server that answers with an older version Synevyr speaks connects at that version. One that shares no version with Synevyr can't connect, and the error names the versions each side speaks, so you know whether to update the server or Synevyr. A server at an address that still uses the HTTP with server-sent events transport from 2024-11-05, which MCP has since replaced, can't connect either.

## In the app

### 1. Connect a server on your machine

Select **Integrations**, under **Platform** in the sidebar. It opens on the **Servers** tab; the **Apps** tab holds remote connect, which [its own tutorial](remote-connect.md) covers, and a card that reads "More App Integrations Coming Soon!" where other apps will go. Until you connect a server, the Servers tab reads "No integrations yet" and "Connect a program on this machine or a server at an address." Choose **Add Integration**, at the top of the page, then fill in:

- **Name**: `notes`. Up to 32 lowercase letters, digits and dashes, starting with a letter. Each tool's name starts with it, so two servers that both offer `search` never clash.
- **Server**: **A program on this machine**.
- **Program**: `npx`. Or choose **Choose File** and pick the program in your system's file picker, so you never type its path.
- **Arguments (optional)**: one per line, in order: `-y`, then `notes-server`, then `/Users/you/Notes`.

Choose **Add**. Under the form, Connecting to the server and then Listing its tools are each marked as they start and finish. Synevyr keeps the integration only once its server lists its tools, so a wrong program leaves nothing behind. Then you're back on **Integrations**, with a card for notes: its kind, its program and how many tools it has. Adding calls `integration.add`, and each stage comes from an `integration.progress` notification. Choose **Cancel** while it works, or leave the page, and nothing is kept.

The app finds `npx` the way your terminal does. On a Mac and on Linux, the first time you add a server on your machine, the app asks your login shell for its variables, as a new terminal window does, so a program you installed with Homebrew or nvm is found even though you opened the app from the Dock or a launcher. It keeps those variables for later adds, and asks your shell again after an add can't find the program, or finds a variable your shell lacks, as the next step shows. If your shell takes more than 10 seconds to start, or its startup files print more than 16 MiB, the app uses its own variables for that add, the daemon log says why, and the next add asks your shell again. Either way, it then stops the shell and anything the shell's startup files started, so nothing it started keeps running. On Windows, the app has the same variables a new terminal gets, and it tries each `PATHEXT` extension, as a terminal does, so `npx` finds `npx.cmd`, and a full path without an extension, such as `C:\Tools\notes-server`, finds `notes-server.cmd` beside it. A path that ends in a period, such as `C:\Tools\notes-server.`, is taken as given with no extension added, as Windows itself takes it. A name it can't find turns **Program** red with "No program called notes-server is on your PATH. Give its full path." Give the full path, or choose **Choose File**. On a Mac or on Linux, you can also add the program's folder to `PATH` in your shell's startup file, such as `~/.zshrc`, and choose **Add** again: the next add asks your shell again, so you don't need to quit the app. A path that names a folder but doesn't start at the top, such as `bin/notes-server`, turns **Program** red too, since an app opened from the Dock or a launcher isn't in any folder you'd pick: "bin/notes-server isn't a full path, so Synevyr can't tell which folder it's in. Choose the program with Choose File, or give its full path." For the same reason, the app passes over a folder on your `PATH` that doesn't start at the top, such as `node_modules/.bin`, and looks in the next one.

Synevyr starts the program with the program's own folder first on its `PATH`, so a script that starts with `#!/usr/bin/env node` finds the `node` installed beside `npx`. A server that downloads itself on its first run, as `npx` and `uvx` do, gets a minute to answer.

Synevyr keeps the program and its arguments in its own files. Don't put a token in an argument; give it as a variable, as the next step shows.

### 2. Give a server a token

Many servers read a token from an environment variable. On the add form, under **Variables (optional)**, choose **Add Variable**, then give its name, such as `TRACKER_TOKEN`, and its value. The value stays hidden as you type. Leave the value blank to take the one your shell has, so you never paste the token at all. A name holds letters, digits and underscores, and starts with a letter or an underscore, so every system can read it. Any other name turns red before the app looks for it in your shell, with the reason Synevyr itself would give: "\"TRACKER-TOKEN\" can't name an environment variable. Use letters, digits and underscores, starting with a letter or an underscore." If your shell doesn't have a variable, its name turns red, the cursor goes to it, and the reason shows under **Variables (optional)**: "TRACKER_TOKEN isn't set in your shell. Set it there, or give its value." If your shell has it, but not as text, the reason says so: "TRACKER_TOKEN is set in your shell, but not to valid text. Change it there, or give its value." On a Mac or on Linux, set it in your shell's startup file, such as `~/.zshrc`, and choose **Add** again: after either reason, the next add asks your shell again, so you don't need to quit the app. Give the same name twice and it turns red the same way: "TRACKER_TOKEN is given more than once. Keep one." On Windows, which reads `tracker_token` and `TRACKER_TOKEN` as one variable, those two count as the same name. Any other variable stays as it was. Change a variable and the red goes away. The cross beside a variable removes it. A double click on the cross removes that one variable, never the one that moves up into its place. From the keyboard, focus stays on the cross in that place, now beside the variable that moved up, or moves to the cross above when you removed the last variable, and to the page's heading when none is left.

To give the server your shell's whole `PATH` in place of the program's folder first, add a variable named `PATH` with its value blank.

Synevyr keeps every value in your system keychain, and only the variable's name in its own files. When a server repeats a value back, in an error or in a tool's result, Synevyr shows `[TRACKER_TOKEN]` in its place, so the value never reaches a model, a log or your screen.

### 3. Connect a server at an address

Choose **Add Integration** again, and this time pick **A server at an address** under **Server**. Give its **Address**, such as `https://tools.example.com/mcp`, and paste its key into **Key (optional)**, which stays hidden. Leave the key blank for a server that takes none. Choose **Add**.

The key goes with each request as a bearer token. Synevyr keeps the key and the whole address in your system keychain, and shows only the host on the card, since some servers take a token in the address itself. If the server turns the key down, **Key (optional)** turns red with the reason under it. An address nothing answers at turns **Address** red the same way. Synevyr won't send a key over plain `http://` to another machine, where anyone on the network could read it, so use the server's `https://` address. An `http://` address on your own machine, such as `http://127.0.0.1:8808/mcp`, is fine.

A name another integration has turns **Name** red with "An integration called notes is already connected. Give this one another name." Typing in a red field clears it.

### 4. See an integration's tools

Each card on **Integrations** shows the server's kind, its program or its host, and how many tools it has. The page gets its list from `integration.list`. Choose **Open** on notes. Its page has two tabs, **Tools** and **Server**.

**Tools** lists each tool with a line saying what it does, and its grade. Every tool from an integration starts at G3, so each call waits for you, since only you know what a server's tools do. Choose **Open Toolkit** to change a grade: the tool's card in the Toolkit names its integration under **Integration**, and its **Level** list goes down to G1, never to G0, which is kept for tools Synevyr ships that only read. The list ends with Auto, which lets the tool's calls run without asking, as [Tools models call](tools.md) shows.

A tool Synevyr can't use safely is left out of **Tools**, and the rest stay. That's one the server describes in a way Synevyr can't read, or one whose name holds a hidden character, such as one that turns text right to left so that `read`, the character, then `fdp.exe` shows as `readexe.pdf`. A zero-width or other invisible character in a name leaves the tool out too: `read_file` with a zero-width space in it looks the same as `read_file` but is another tool. You'd approve a call under a name that isn't the tool's own, so Synevyr never offers it. A character in a name that changes how the letter before it looks, such as a variation selector, or one that draws as blank space, such as a Hangul filler, leaves the tool out as well, since either can make one name look like another, or like nothing at all. A name in any language is fine, such as `読む` or `파일읽기`, as long as nothing in it is hidden. A tag character anywhere in a tool's title, description or inputs leaves it out as well. Tag characters draw as nothing, but a model reads them as letters, so they could carry instructions you'd never see. Any other hidden character in a tool's description doesn't leave the tool out: it shows in its place as a small marked code, such as `U+202E`, here and in the Toolkit. One in a note about the server's last connection shows the same way, on the integration's card and its page. The daemon log says which tool was left out and why, naming the character by its code, such as `U+200B` for a zero-width space, with the server's token and variables blanked. A name longer than 128 characters shows there by its first 128. [Read the logs](desktop-app.md#read-the-logs) says where to find it.

Synevyr checks the tools it saved each time it starts, too. A tool saved before Synevyr checked for a character is left out from that start on, the same way, without waiting for you to choose **Refresh**, and the log names it as **Tools** showed it.

Now ask something only your notes know in **Chat**, such as `What did I write about the budget?` The call to `notes.search` shows on a card with every argument and waits for you to choose **Approve** or **Decline**, as [Tools models call](tools.md) shows. Synevyr starts a server on your machine on its first call, and starts it again if it stops.

If a server failed the last time Synevyr reached it, its card and its page say "Its last connection failed." followed by why. For a server over the network, the why names the cause, such as "Connection refused" on a Mac or Linux when nothing answers at the address, or "end of file before message length reached" when the connection dropped partway through a reply. It never repeats the address, so a token in it stays hidden. The note goes away the next time the server works.

### 5. Refresh a server's tools

When a server gains or drops tools, after an update for example, open it, select the **Server** tab and choose **Refresh**. The same two stages show while it works, with any note about its last connection hidden until the refresh ends, and **Tools** then lists what the server offers now. This calls `integration.refresh`. A tool you'd graded keeps its grade. While it works, **Refresh** gives way to **Cancel** in the same place, and comes back when the refresh ends. Choose **Cancel** and the integration keeps the tools it had. They're two buttons, so a double click on **Refresh** never cancels the refresh it just started, and from the keyboard focus moves from one to the other as they swap. If the server can't be reached, the page says "Couldn't refresh notes." followed by why, in place of any note about its last connection, and the integration keeps its tools. While a refresh runs, **Delete** on the last card waits, and the card says "Delete waits until the refresh ends." If notes is removed from somewhere else meanwhile, such as a terminal, the refresh keeps nothing and says "notes was removed during the refresh, so the tools it found weren't kept."

### 6. Remove an integration

On the **Server** tab, choose **Delete** on the last card, then **Delete Integration**. **Cancel** takes the place where **Delete** was, so a second click there cancels instead of deleting, while a double click on **Delete** leaves both open. A double click on **Delete Integration** deletes it once: the second click does nothing, whether it lands while the delete goes through or on **Integrations** once that page has opened. You're back on **Integrations**, and its card is gone. This calls `integration.remove`: Synevyr stops the server, takes its tools away from every model, forgets the grades you gave them, and deletes its values from your keychain.

An integration whose tools a saved [playbook](playbooks.md) offers stays, so a playbook never loses a tool by surprise. The page says why and names the playbooks, such as "Couldn't remove notes. Tools from notes are offered by Note keeper. Take them out of those playbooks, then remove notes." Take the tools out of each playbook, then delete the integration again.

## In a terminal

The `synevyr` command does everything the app does here. Any program connected to Synevyr can do the same through the method each step names. These steps use the same examples, so if you followed the app steps, notes is connected already: read along, or give yours another name.

### 7. Connect a server on your machine

Give the integration a name, then the server's program and its arguments after `--`:

```console
$ synevyr integration add --name notes -- npx -y notes-server /Users/you/Notes
Connecting to the server.
Listing its tools.
Connected notes with 2 tool(s):
  notes.read  G3
  notes.search  G3
Calls at G3 wait for you. Change a tool's grade with `synevyr tool grade`.
```

Synevyr started the program, asked for its tools, and kept the integration only once both worked, so a mistyped command leaves nothing behind. Each tool's name starts with the integration's name, so two servers that both offer `search` never clash. The name is up to 32 lowercase letters, digits and dashes, starting with a letter.

`synevyr` finds `npx` on your `PATH` the way your shell does and hands Synevyr its full path, even from a folder on your `PATH` that doesn't start at the top, such as `node_modules/.bin`, which it looks in from the folder you're in. On Windows it tries each extension in `PATHEXT` too, as `cmd.exe` does, so `npx` finds `npx.cmd`, and a full or relative path without an extension, such as `bin\tracker-server`, finds `tracker-server.cmd` beside it. As in the app, Synevyr starts the program with its own folder first on its `PATH`, and `--env PATH` gives it your shell's whole `PATH` instead. A server that downloads itself on its first run, as `npx` and `uvx` do, gets a minute to answer.

This calls `integration.add`. Each line before `Connected` comes from an `integration.progress` notification on the request, first with stage `connecting`, then `listing`. Press Ctrl-C at either stage and nothing is kept.

Synevyr keeps the command and its arguments in its own files. Don't put a token in an argument; give it as a variable, as the next step shows.

### 8. Give a server a token

Many servers read a token from an environment variable. Give each variable with `--env`:

```console
$ synevyr integration add --name tracker --env TRACKER_TOKEN --env TRACKER_SITE=acme -- /usr/local/bin/tracker-server
Connecting to the server.
Listing its tools.
Connected tracker with 1 tool(s):
  tracker.issues  G3
Calls at G3 wait for you. Change a tool's grade with `synevyr tool grade`.
```

`--env NAME=VALUE` gives a value: everything after the first `=`, so `--env QUERY=a=b` gives `QUERY` the value `a=b`. `--env NAME` alone takes the value your shell has, so a token never sits on the command line or in your shell's history. If your shell doesn't have it, the command stops before it reaches Synevyr:

```console
error: TRACKER_TOKEN isn't set in your shell. Set it there, or give its value.
Give each variable as --env NAME=VALUE.
```

If your shell has it, but not as text, the error says "TRACKER_TOKEN is set in your shell, but not to valid text. Change it there, or give its value." Give the same name twice and the command stops too, since Synevyr won't guess which value you meant:

```console
error: TRACKER_TOKEN is given more than once. Keep one.
Give each variable as --env NAME=VALUE.
```

On Windows, which reads `tracker_token` and `TRACKER_TOKEN` as one variable, those two count as the same name.

A name holds letters, digits and underscores, and starts with a letter or an underscore. `synevyr` checks each name before it looks in your shell, and stops with the reason Synevyr itself would give:

```console
error: "TRACKER-TOKEN" can't name an environment variable. Use letters, digits and underscores, starting with a letter or an underscore.
Give each variable as --env NAME=VALUE.
```

Synevyr keeps every value in your OS keychain, and only the variable's name in its own files. When a server repeats a value back, in an error or in a tool's result, Synevyr shows `[TRACKER_TOKEN]` in its place, so the value never reaches a model, a log or your screen.

### 9. Connect a server at an address

Give its address with `--url`. If it takes a key, type the key at a hidden prompt with `--ask-key`:

```console
$ synevyr integration add --name search --url https://tools.example.com/mcp --ask-key
API key for search:
Connecting to the server.
Listing its tools.
Connected search with 1 tool(s):
  search.query  G3
Calls at G3 wait for you. Change a tool's grade with `synevyr tool grade`.
```

The key goes with each request as a bearer token. Synevyr keeps the key and the whole address in your OS keychain, and shows only the host, since some servers take a token in the address itself. To pipe the key in from a password manager or a script, use `--key-stdin` instead. Leave both out for a server that takes no key. A key is never the value of a flag, which your shell's history would keep.

If the server turns the key down, the error says so, and the line under it says how to give the key again:

```console
Type the key at a hidden prompt with --ask-key, or pipe it in with --key-stdin.
```

Synevyr won't send a key over plain `http://` to another machine, where anyone on the network could read it. Use the server's `https://` address. An `http://` address on your own machine, such as `http://127.0.0.1:8808/mcp`, is fine.

### 10. See your integrations

```console
$ synevyr integration list
NAME     KIND    SERVER             TOOLS
notes    local   npx                2
search   remote  tools.example.com  1
tracker  local   tracker-server     1
```

This calls `integration.list`. The server column shows a local server's program by its file name, and a remote server by its host. Neither the arguments nor any value you gave appears.

If a server failed the last time Synevyr reached it, a line under the table says why, such as `notes failed last time:` followed by what went wrong. The line goes away the next time the server works.

The tools show up in `synevyr tool list` too, each at G3 with a floor of G1:

```console
$ synevyr tool list
TOOL              GRADE  FLOOR  AUTO
code.run          G1     G1     off
math.calculate    G0     G0     off
memory.search     G0     G0     off
memory.suggest    G1     G1     off
runs.read_output  G0     G0     off
time.now          G0     G0     off
web.fetch         G2     G2     off
workspace.list    G0     G0     off
workspace.read    G0     G0     off
workspace.write   G1     G1     off
notes.read        G3     G1     off
notes.search      G3     G1     off
search.query      G3     G1     off
tracker.issues    G3     G1     off
Calls at G2 and G3 wait for you to approve them, unless the tool is on Auto.
```

Synevyr's own tools come first, then each integration's, by the integration's name. `tool.list` marks each integration's tool with the integration it comes from.

### 11. Approve a model's call

Ask something only your notes know:

```console
$ synevyr ask --workspace 1 "What did I write about the budget?"
notes.search wants to run at G3 with {"query":"budget"}. Allow it? [y/N] y

Your notes from March say the budget closes on the 30th.
(ollama/llama3.2)
```

The call waited because `notes.search` runs at G3. Synevyr showed the tool and its exact arguments before anything reached the server. Type `y` to run it; anything else declines it, and the model answers without it. A model calls a tool by a name made only of letters, digits, `_` and `-`, so it calls this one `notes_search`, and Synevyr shows you the name you know.

Synevyr starts a local server on its first call, not when Synevyr starts, and keeps it running for the calls after. If the server stops or crashes, the next call starts it again. You don't need to do anything.

### 12. Lower a tool's grade

Once you trust a tool, say one that only reads your notes, let it run without asking:

```console
$ synevyr tool grade notes.search G1
notes.search runs at G1 now. Its calls run without asking.
```

This calls `tool.grade`. A tool from an integration can go down to G1, never to G0:

```console
$ synevyr tool grade notes.search G0
error: notes.search comes from an integration, so it can't run below G1. G0 is kept for tools Synevyr ships that only read.
Run `synevyr tool list` to see each tool's floor.
```

### 13. Refresh a server's tools

When a server gains or drops tools, after an update for example, ask Synevyr to list them again:

```console
$ synevyr integration refresh notes
Connecting to the server.
Listing its tools.
Refreshed notes with 3 tool(s):
  notes.read  G3
  notes.search  G1
  notes.write  G3
Calls at G3 wait for you. Change a tool's grade with `synevyr tool grade`.
```

This calls `integration.refresh`. A tool you'd graded keeps its grade, and a tool the server dropped loses it. A playbook that offered a dropped tool keeps its name, so an answer with that playbook goes without the tool until the server offers it again. If the server can't be reached, the refresh fails, the integration keeps the tools it had, and `synevyr integration list` shows why.

### 14. Remove an integration

```console
$ synevyr integration remove notes
Disconnected notes and deleted its tools and secrets.
```

This calls `integration.remove`. Synevyr stops the server, takes its tools away from every model, forgets the grades you gave them, and deletes its values from your keychain. A name no integration has stops like this:

```console
$ synevyr integration remove notes
error: No integration is called notes.
Run `synevyr integration list` to see every integration.
```

Had a saved [playbook](playbooks.md) offered one of notes' tools, the remove would have stopped instead, so a playbook never loses a tool by surprise. The error names the playbooks:

```console
$ synevyr integration remove notes
error: Tools from notes are offered by Note keeper. Take them out of those playbooks, then remove notes.
Run `synevyr playbook show <name>` for each one, then save it again with `synevyr playbook save --replaces <name>`, leaving out this integration's tools.
```

Adding a name that's taken stops too, with a line under the error that says to choose another name with `--name`, or to remove the integration first.

An update to Synevyr can build in a tool under a name one of your integrations' tools already has, such as `time.now` for an integration called time with a tool called now. From then on, models get none of that integration's tools, and `synevyr integration list` says why. Remove it and add it again under another name with `--name`. Removing it leaves the grade you gave the built-in tool alone, and a playbook that offers the built-in tool doesn't stop the remove.

## From your own client

Integrations came in protocol 1.5. These are the methods:

| Method | Params | Answers with |
| --- | --- | --- |
| `integration.list` | none | `integrations`: each with `name`, `kind` (`stdio` or `http`), `display`, `tools` and `last_error` |
| `integration.add` | `name`, and `server`: `{"kind": "stdio", "command", "args", "env"}` with an absolute `command`, or `{"kind": "http", "url", "key"}` | the integration, as `integration.list` shows it |
| `integration.refresh` | `name` | the integration, with the tools its server offers now |
| `integration.remove` | `name` | `{}` |

`integration.add` and `integration.refresh` send `integration.progress` notifications with `request`, `integration` and `stage`, and stop on `$/cancel`. Each tool in `tool.list` from an integration has `integration` set to its name.

Each refusal names the param to fix in its `data.field`, when there's one:

| Code | Name | When |
| --- | --- | --- |
| 1500 | `INTEGRATION_EXISTS` | `integration.add` gives a name another integration has, at `/name` |
| 1501 | `INTEGRATION_NOT_FOUND` | No integration has the name, at `/name`. `integration.refresh` answers it too for an integration removed before the refresh finished, and keeps nothing it found, even when another integration was added under the name meanwhile |
| 1502 | `INTEGRATION_FAILED` | The server couldn't be started, reached or listed: at `/server/command` for a program that can't start, `/server/key` when the server turns the key down, `/server/url` when it can't be reached or answers with an error, and at no field when the server itself failed |
| 1503 | `TOOL_NAME_CONFLICT` | A tool would share a name with one of Synevyr's, at `/name`, or two of the server's tools would share one model name, at no field |
| 1504 | `INTEGRATION_IN_USE` | `integration.remove` names an integration whose tools a saved playbook offers, at `/name`. The message names the playbooks |

`integration.add` refuses anything else wrong with `INVALID_PARAMS` at the field, such as `/server/command` for a path that isn't a full path, `/server/url` for an address that isn't `https://` or `http://`, or the variable's own field for a variable name with a dash, such as `/server/env/TRACKER-TOKEN`, for a value holding a NUL character, which no program's variable can hold, or on Windows for a name that differs from another only in case, such as `tracker_token` beside `TRACKER_TOKEN`, with "tracker_token is given more than once. Keep one." A variable's field is its name after `/server/env/`, with a `~` written as `~0` and a `/` as `~1`, as JSON Pointer (RFC 6901) writes them, so `a/b` is `/server/env/a~1b`. The app marks that variable's name, and a terminal says to give each variable as `--env NAME=VALUE`. The app and `synevyr` hold a variable's name to the same rules, with the same reason at the same field, before they look in your shell, so a name refused there never reaches `integration.add`.

## What to try next

- Connect a server your team runs, and lower the grade of each tool that only reads.
- Give a playbook the tools of one integration, with [Playbooks](playbooks.md).
- Read how grades and approvals decide which calls wait, in [Tools models call](tools.md).

## Keywords

tutorial, integrations, integration, Integrations screen, Add Integration, No integrations yet, Refresh and Cancel, double click on Refresh, Choose File, file picker, Variables, variable marked, variable field, remove a variable, double click, /server/env, JSON Pointer, Refresh, Delete Integration, double click on Delete Integration, double click on Delete, Delete waits, removed during the refresh, tool left out, hidden character, marked code, U+202E, daemon log, full path, relative path, path ending in a period, Open Toolkit, in the app, in a terminal, login shell, shell read again, .zshrc, try again without quitting, program not on your PATH, add a folder to PATH, node_modules/.bin, PATH folder that doesn't start at the top, MCP, Model Context Protocol, MCP server, local server, remote server, stdio, Streamable HTTP, npx, uvx, PATH, PATHEXT, program folder first, environment variables, token, API key, bearer token, OS keychain, secrets, G3, G1, floor, approvals, refresh, remove, synevyr integration add, synevyr integration list, synevyr integration refresh, synevyr integration remove, --name, --env, variable given twice, keep one, not valid text, NUL character, --url, --ask-key, --key-stdin, synevyr tool list, synevyr tool grade, synevyr ask, integration.list, integration.add, integration.progress, integration.refresh, integration.remove, tool.list, tool.grade, INTEGRATION_EXISTS, INTEGRATION_NOT_FOUND, INTEGRATION_FAILED, TOOL_NAME_CONFLICT, INTEGRATION_IN_USE, playbooks, Cancel in place, protocol 1.5, zero-width space, invisible character, tag character, U+200B, variation selector, Hangul filler, blank space, saved tools checked at start, Connection refused, last connection failed, MCP version, protocol version, versions Synevyr speaks, 2025-06-18, version refused, asked again, no shared version, built-in tool name, update builds in a tool, time.now
