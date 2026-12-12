---
covers:
  - daemon.status
  - provider.catalog
  - provider.add
  - provider.list
  - provider.remove
  - model.list
  - session.complete
  - session.delta
  - chat.list
  - chat.get
  - chat.delete
  - $/cancel
---

# The Synevyr app

The Synevyr app puts everything in one window: connect your AI platforms, see their models, and chat with any of them. You install it and open it like any other app, and you never need a terminal.

You need:

- The Synevyr installer for your computer. Step 1 says which file that is.
- An API key for a hosted platform, or a local model server such as Ollama already running.

## 1. Install the app

Synevyr runs on macOS 11 or later, Windows and Linux, on Intel and ARM processors. Download the installer for your computer from Synevyr's page in Carpathian's store, carpathian.ai/apps/synevyr.

- **Mac:** open `Synevyr_0.1.0_universal.dmg` and drag Synevyr into Applications. The same app runs on Apple silicon and Intel Macs.
- **Windows:** open the `-setup.exe` installer and follow its steps. If you built Synevyr yourself, the `.msi` works too.
- **Linux:** open the `.AppImage`: in your file manager, open the file's properties, allow it to run as a program, then open it. It carries the library the tray icon needs inside it, and uses the CA certificates your system already has, which Synevyr checks each provider's identity with. If you built Synevyr yourself, you can open the `.deb` on Debian or Ubuntu, or the `.rpm` on Fedora or openSUSE, in your software installer instead. Either one also installs that library and your system's CA certificates.

The Mac app is signed by Carpathian and checked by Apple, so the first time you open it, your Mac only asks whether to open an app you downloaded. Select **Open**. The Windows installer isn't signed yet, so Windows may warn you the first time: select **More info**, then **Run anyway**.

## 2. Open the app

Open Synevyr from Applications, the Start menu or your app launcher. The window opens on **Home**: what needs you and what's running. Its counts stay blank until Synevyr answers, so a count never reads 0 while it's still loading. Home, **Runs** and **Agents** refresh every two seconds in place, so a row you've selected or a tab you've moved to with the keyboard stays where it is. A page with nothing on it yet says so, such as "No runs yet", with a line on what goes there. The button that adds one, such as **New Playbook**, is always at the top of the page.

The window is dark whether your computer is set to light or dark, and so are its scrollbars, dropdowns and right-click menus. On a Mac and on Windows the title bar is dark too. On Linux, Synevyr asks your desktop for a dark title bar, and whether you get one depends on the desktop and its theme. The menu bar or tray menu follows your computer's own setting. On a Mac, the highlighted item in any menu, such as a right-click menu or a dropdown's list, takes the accent color you picked in System Settings.

The sidebar is split in three. **Work** holds Home, Workspaces, Chat, Approvals and Runs, where you'll spend your time. Workspaces are the folders where models write and run code, and that page lists, reads, deletes and clears their files; [Workspaces](workspaces.md) walks through them. A run is yours to steer from its page: give each step turns to work toward its goal, approve a call once and let the run go on with that tool, send the model an instruction while it works, and see when the model reports a step's goal met. [Runs](runs.md) walks through each. **Library** holds Playbooks, the Toolkit, Skills and Memories. Playbooks are roles a model takes on, such as Writer or Researcher, each with its own instructions and tools; [Playbooks](playbooks.md) walks through them. The Toolkit holds the tools a model can call while it answers, such as reading the clock or fetching a web page; [Tools models call](tools.md) walks through them. Skills are know-how a playbook includes, such as how to triage a phishing report; [Skills](skills.md) walks through them. The Playbooks and Skills pages group each under its category, such as Research or Defense, and you set a category in the editor. Memories are facts a playbook keeps for later answers, and the count beside **Memories** says how many a model suggested are waiting for you to keep or discard; [Memories](memories.md) walks through them. **Platform**, at the bottom, holds Agents, Connections, Integrations, Access and Settings, which you set up once. Integrations are MCP servers you connect, such as one for your notes or your issue tracker, so models can call their tools; [Integrations](integrations.md) walks through them, with no terminal needed. Access shows Carpathian's access levels, such as Red Team, which open the playbooks in gated categories once Carpathian approves your application. Settings holds your Carpathian account: you sign in there, and it shows your name, email and level; [Your Carpathian account](carpathian-account.md) walks through signing in and applying. The **Approvals** and **Memories** counts check every two seconds, and go down as soon as you decide something on their pages. The bottom of the sidebar reads by Carpathian AI: select **Carpathian AI** to open Synevyr's page at carpathian.ai/synevyr in your web browser. If Synevyr can't open your browser, a note under the link gives the page's address and what to do: set a default browser in your system settings, or open the address yourself.

The window only ever shows Synevyr. On a Mac or on Linux, the link's right-click menu also offers **Open Link**: that opens the page in your browser as well, and the window stays where it was.

When you add a server on your machine under **Integrations**, the app finds its program the way your terminal does. On a Mac and on Linux it asks your login shell for its variables the first time you add one, then stops the shell and anything the shell's startup files started, after 10 seconds at most. It keeps those variables for later adds. When an add can't find the program, or says a variable isn't set in your shell or isn't text there, the next add asks your shell again, so you can fix `PATH` or the variable in your startup files, such as `~/.zshrc`, and try again without quitting the app. A shell that fails, prints too much or takes too long is asked again at the next add too. Give the program by name, by its full path, or with **Choose File**. A path that doesn't start at the top, such as `bin/notes-server`, turns **Program** red, since an app opened from the Dock or a launcher isn't in any folder you'd pick, and for the same reason a folder on your `PATH` that doesn't start at the top, such as `node_modules/.bin`, is passed over. A variable whose value you left blank and your shell doesn't have, or has but not as text, turns that variable's name red, and no other. So does a name you gave twice, or one no system can read as a variable, such as `TRACKER-TOKEN`. [Integrations](integrations.md) says what each one means. On an integration's page, a failed **Refresh** shows one note saying why, in place of the one about its last connection, and **Delete** waits until a refresh ends.

If Synevyr is already running on this computer, the app uses it. If not, the app runs its own. **Settings** tells you which, on the **Runs** row of the **Synevyr Service** card: **Inside this app** or **On its own**. Every row in Settings reads the same way: the setting's name and what it does on the left, and its switch or value on the right.

If something stops Synevyr from starting, a box says why instead of the window opening. [When Synevyr can't start](#when-synevyr-cant-start) says what each reason means and what to do.

## 3. Keep it running

Closing the window doesn't quit Synevyr. It stays in the menu bar on a Mac and in the tray on Windows and Linux, so your agents can still reach it and your runs keep going.

The icon is the Synevyr mark: mountains and pines above a lake. On Windows and Linux it's in blue. On a Mac it takes the menu bar's own color, black on a light bar and white on a dark one, like the icons beside it.

To get the window back:

- **Mac:** click the Synevyr icon in the menu bar and choose **Open Synevyr**, or open the app again from Applications.
- **Windows:** click the Synevyr icon in the tray. Right-click it for the menu.
- **Linux:** click the Synevyr icon and choose **Open Synevyr**, or open the app again from your launcher. GNOME shows tray icons only with the AppIndicator extension turned on. Without it, opening the app again still brings the window back.

To have Synevyr running whenever you sign in, open **Settings** and turn on **Open at login**, with its switch or by selecting its name. It starts in the background with no window, ready for your agents. It's off until you turn it on, and it only applies to you, not to other people who sign in to the same computer. If you move the app or install a newer one, it starts the copy you opened last. On a Mac, Open at login won't turn on for a copy you open straight from the disk image, which is gone once you eject it, or from Downloads before you move it, which macOS runs from a temporary folder. Drag Synevyr into Applications, open it from there, then turn it on. Turn it off before you remove Synevyr, so your computer stops trying to start it. If Synevyr can't reach your computer's login items, Synevyr still opens, but the switch stays off and can't be turned on, with the reason below it. You can add Synevyr to the login items in your system settings instead. While Settings is still reading whether Open at login is on, the switch keeps its place without showing on or off, so the **Logs** card below it never moves.

To stop Synevyr, choose **Quit Synevyr** from the icon's menu, or select **Quit Synevyr** in **Settings**. When Settings says Synevyr runs inside this app, quitting stops any run in the middle of a step, and the next time Synevyr opens, **Runs** shows it failed with "Synevyr stopped while this run was going." A run waiting for your approval isn't lost. It keeps waiting, still counted under **Approvals**, and you can approve or reject it once Synevyr opens again.

## 4. Connect a provider

Open **Connections**. On the **Providers** tab, pick a platform, paste its API key, and select **Connect**. For a local server such as Ollama, leave the key blank.

Nothing is saved until the platform answers. When it does, you'll see the provider listed with its model count. Keys go to your system keychain, never to a file. Connecting calls `provider.add`; the list comes from `provider.list`, and the platform choices from `provider.catalog`.

If it can't connect, the field with the problem turns red with the reason under it. A key the platform turns down shows under **API key**, an address nothing answers at shows under **Address**, and a name that's already taken shows under **Name (optional)**. Fix it and the red goes away as you type. Picking another **Platform** clears every red field at once, since the reasons were about the platform you tried. A problem with no single field to point at, such as a reply the app can't read, shows below **Connect** instead.

Connecting a second account on the same platform? Give it a name, such as `openai-work`.

## 5. See your models

The **Models** tab lists every model your providers offer, grouped by provider. Select **Refresh** to ask them again. A provider that couldn't be reached shows why, in your system's words, such as that the connection was refused when nothing answers at its address, and the rest still list. A model that can't call tools carries a **No tools** pill, once Synevyr has asked it something. This tab calls `model.list`. Select **Chat** next to a model to talk to it, as step 6 shows.

## 6. Chat with a model

**Chat** is where you talk to any model you've connected: a quick question before you build a playbook around it, or a longer back-and-forth. It sits under **Work** in the sidebar, after Home and Workspaces.

1. Select **Chat** in the sidebar. If no provider is connected yet, you'll see "No models connected yet". Select **Open Connections** and go back to step 4. Every chat happens in a workspace, a folder for one of your projects, so if you haven't made one yet you'll see "No workspaces yet". Select **New Workspace**, give it a name, and select **Create Workspace**. The switcher at the top of the sidebar shows the workspace you're in, and [Workspaces](workspaces.md) shows the rest.
2. Pick a model from the **Model** list at the top. Chat keeps your pick while you move around the app. To start from a model on the **Models** tab, select **Chat** next to it instead. A provider that couldn't be reached shows why above the list, and its models are left out until it answers. A model that can't call tools reads "No tools" after its name. Beside **Model**, **Playbook** gives the model a role, such as Writer, with its own instructions and tools; it starts at No playbook, and [Playbooks](playbooks.md) shows what each one does.
3. Before your first message, the middle of the page asks "What should we work on?" and lists what the model can do in this workspace, with the message box right under it. Type in the rounded box and press Enter, or select the round **Send** button at its right end. Shift and Enter adds a new line, and the box grows as you write. If you type with an input method, such as one for Japanese or Chinese, Enter first finishes the word you're composing, and the next Enter sends. The message box is blank until you type, with no model named in it, since the **Model** list above already says which one you're talking to. The reply streams in as the model writes it, through `session.complete` and its `session.delta` updates. Your messages sit on the right in a blue bubble with white text. Each reply sits on the left in a darker bubble with a thin border. Under it, a small line names the provider and model that answered, such as `ollama/llama3.2`, and once the reply is done a **Copy Reply** button there puts its text on your clipboard. Until its first words arrive, the bubble holds three dots that pulse in turn while the model works, and the words then take their place. The dots hold still when your computer is set to reduce motion, and they don't show while a tool call waits for you, since the model is waiting then too. A model can write characters that don't show on screen, such as one that flips the text after it to read right to left, so the reply shows each one as a small marked code in the place it sits, such as `U+202E`, and keeps its line breaks, Windows line endings included, which show as plain line breaks. Your own messages show as you typed them. When the model calls a tool, the reply shows a card for the call, and a call that reaches outside your machine waits for you to select **Approve** or **Decline**, as [Tools models call](tools.md) shows. A reply from a model that can't call tools carries a **No tools** pill.
4. Keep going. Each message goes with the whole conversation so far, so the model knows what you've already said. A model's thinking never shows in its reply, yet some models need theirs back: DeepSeek refuses a conversation with tool calls when its earlier replies come back without their reasoning. Chat keeps that reasoning with each reply, out of view, and sends it back to the model that wrote it, never to another. You can switch models between messages, and the next one picks up the same conversation.
5. Select **Stop** to end a reply early. While a reply streams, the round **Send** button gives way to a round **Stop** button, outlined in blue instead of filled, and **Send** comes back once the reply ends. They're two buttons in the same place, so a double click on **Send** never stops the reply it just started. From the keyboard, focus moves from **Send** to **Stop** and back as they swap. Stopping sends `$/cancel`, and the provider call stops too. What the model wrote so far stays, marked Stopped. Leaving Chat mid-reply stops it the same way, so nothing keeps writing where you can't see it. A tool call still waiting for you never runs, and its card reads Stopped. A call that finished before you stopped keeps its own card, Done or Failed, so you can still see what ran.
6. Select **New Chat** to clear the conversation and start over.
7. Select **Past Chats** to see the chats you've had in this workspace, newest first. Each one is named after the first line of your first message and shows the model that answered. Select one to open it, and keep going where you left off. Select **Delete**, then **Delete Chat**, to remove one for good. **Back to Chat** returns to the chat you had open.

If a model can't answer, the conversation says so and why, and what you typed goes back in the message box so you can send it again. Every chat is saved after each reply, in Synevyr's data folder on this computer, so it's still there after you quit, through `chat.list`, `chat.get` and `chat.delete`. Deleting a workspace deletes its chats. Each message it sends and each reply also go into the model log on this computer, as [Read the logs](#read-the-logs) explains.

## 7. Disconnect a provider

On the **Providers** tab, select **Disconnect** on the provider's card, then **Disconnect and delete key**. This removes the key from your keychain and calls `provider.remove`. Changed your mind? Select **Cancel**. It takes the place where **Disconnect** was, at the right edge of the card, with **Disconnect and delete key** to its left, so a second click where you first clicked cancels instead of deleting the key, while a double click on **Disconnect** leaves both open. From the keyboard, focus moves to **Cancel** when the two buttons appear, and back to **Disconnect** when you cancel. When you disconnect from the keyboard, focus then moves to **Disconnect** on the next provider's card, or on the one above when you disconnected the last, and to the page's **Connections** heading when none is left. A double click on **Disconnect and delete key** disconnects one provider: the second click does nothing, so it can't disconnect the next provider when that card moves up into its place with its own **Disconnect and delete key** open.

## What's next

[Playbooks](playbooks.md) shows how to put a job's steps in a playbook as Plays and run them, and [Runs](runs.md) how to follow a run. [Tools models call](tools.md) shows the Toolkit, how to change a tool's grade, and how to approve a call in Chat or **Approvals**. [Integrations](integrations.md) connects your own MCP servers, so their tools join the Toolkit. [Workspaces](workspaces.md) shows the folders where models keep files and run the Python they write, one for each playbook. The same service also answers the `synevyr` command and any agent you point at it; [Your first answer through Synevyr](first-answer.md) walks through the command side. **Settings** shows what's running, which calls `daemon.status`.

## When Synevyr can't start

If something stops Synevyr from starting, you'll see a box titled **Synevyr couldn't start** that gives the reason. Select **OK** and Synevyr closes, with no window or icon left behind. The same box shows when Open at login starts Synevyr in the background, so a failed start at sign-in never goes unnoticed. Most reasons end with what to do. Do that, then open Synevyr again.

The reasons you're most likely to see:

- **A folder that "already holds files and other accounts can open it".** Synevyr keeps its files in one folder for your account, and the message names it. Synevyr makes that folder private when it creates it, but when the folder already holds files and other accounts can open it, Synevyr won't change who can open it on its own. Make it private to your account. On a Mac, select the folder in Finder, choose **File**, then **Get Info**, and under **Sharing & Permissions** set every name but yours to **No Access**. On Linux, open the folder's **Properties** in your file manager and, under **Permissions**, set the group and others to **None**. Windows doesn't show this one.
- **A Synevyr daemon that "is already running".** The daemon is the part of Synevyr that runs in the background and does the work. Another copy of it, such as one started by the `synevyr` command, began serving your account at the moment the app started its own. Use that one, or quit it, then open the app again.
- **A file or folder Synevyr "could not" read, create, restrict or remove.** Synevyr couldn't set up the folder it keeps its files in. The message names the file and what your computer reported, such as `Permission denied`, then what to check: that your account can open the folder, write there, or owns it. Fix that, then open Synevyr again.
- **Synevyr "could not listen on" its socket.** The socket, or the pipe on Windows, is how the app and your agents reach Synevyr. The folder is fine, so open Synevyr again, and restart your computer if it keeps happening.
- **A state store "from a newer Synevyr".** The state store is the file where Synevyr keeps your providers, playbooks and runs. A newer version of Synevyr wrote it, and this copy is older. Install the newest Synevyr, then open it.
- **A state store that "failed" because the "database or disk is full".** Your disk has no room left for Synevyr's files. Free up some space, then open Synevyr again.
- **A state store that "failed" for another reason.** Open Synevyr again, and restart your computer if it keeps happening.
- **Synevyr "couldn't open its window or its icon".** Restart your computer, then open Synevyr again. On Windows, if it still won't open, Microsoft Edge WebView2 Runtime, which draws Synevyr's window, may be damaged. Synevyr's installer installs it only when it's missing, so installing Synevyr again leaves a damaged copy as it is. Download the runtime from Microsoft's page, [Download Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/consumer), install it, then open Synevyr again. Or have Windows repair it: open **Settings**, then **Apps**, then **Installed apps**, or **Apps & features** on Windows 10. Find **Microsoft Edge WebView2 Runtime**, choose **Modify** from the **...** menu beside it, or under it on Windows 10, then choose **Repair**. Once it's done, open Synevyr again.
- **Synevyr "could not set up secure connections".** Only on Linux. Synevyr checks each provider's identity with your system's CA certificates, and it found none. Install them through your software manager: the package is `ca-certificates` on most systems. Then open Synevyr again.
- **Synevyr's socket "is" too many "bytes long".** Only on a Mac and on Linux. The socket sits in the folder Synevyr keeps its files in, and its whole path can be at most 103 bytes on a Mac and 107 on Linux. The app keeps its files in your account's folder, such as `/Users/you/Library/Application Support/ai.Carpathian.Synevyr` on a Mac or `/home/you/.local/share/synevyr` on Linux, so a very long path to your account's folder can run past that. The app always uses that folder. The `synevyr` command can use another: run Synevyr from a folder with a shorter path by giving `--home <folder>` on every command, as [Your first answer through Synevyr](first-answer.md) shows.
- **"This copy of Synevyr is incomplete".** Something is missing from the copy you have. Install Synevyr again, then open it.
- **Synevyr "could not find a home folder".** Your computer reports no home folder for your account, and Synevyr keeps its files there. Sign out and back in, then open Synevyr again. If it happens again, ask whoever manages this computer to give your account a home folder.
- **A pipe "served by another account's process".** Only on Windows. Another account's program holds the name Synevyr answers on, so Synevyr sent it nothing. Restart your computer, then open Synevyr again. If it happens again, tell whoever manages this computer.
- **The connection to the daemon "failed" or was "closed".** Open Synevyr again. If the connection keeps failing, restart your computer.
- **Synevyr "hit a bug while it was starting".** Something inside Synevyr went wrong, and the message says what. Open Synevyr again. If the same box comes back, send the message to Carpathian so it can be fixed.

Any other reason names what went wrong. If you opened Synevyr from a terminal or a script, it also exits with code 1, so the script can tell it didn't start.

## Read the logs

Synevyr keeps two logs on this computer, side by side in one folder:

- The **model log**, `model-calls.jsonl`, holds every question Synevyr puts to a model and the answer that came back. Open it when a reply looks wrong and you want to see exactly what the model was sent.
- The **daemon log**, `daemon.log`, holds what went wrong inside Synevyr, such as an integration that wouldn't close or a connection your computer refused. Open it when something stopped working and the app didn't say why.

To get to them, open **Settings** and select **Open Folder** on the **Logs** card. The folder opens in Finder on a Mac, in File Explorer on Windows, and in your desktop's file manager on Linux. If your computer can't open it, the card says so and names the folder, so you can open it yourself. The folder is:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/ai.Carpathian.Synevyr` |
| Windows | `%LOCALAPPDATA%\Carpathian\Synevyr\data` |
| Linux | `~/.local/share/synevyr` |

Any text editor opens either log.

### The model log

The model log has one line per call. It covers Chat, every step of a run, and the `synevyr` command alike. Each line is written when its call ends, and says:

- When the call started, and how long it took.
- Which provider and model answered, and which app asked, such as `synevyr-app/0.1.0`. A step of a run also names its run and step.
- Every message sent, and the reply as you saw it, without the pieces it streamed in. The reasoning Chat keeps with a reply, out of view, stays out of the log too.
- How it ended: `completed`, `failed` with the error you saw, or `cancelled` with what the model wrote before it stopped.
- Why the model stopped and how many tokens went in and out, when the provider reports them.
- For a step that was waiting on a tool call when Synevyr quit, one more line once you decide the call, marked `"resumed": true`. It holds what the model wrote before Synevyr quit, under the model that wrote it even if the step's playbook moved to another model since, and how the call ended, with no token counts, since the model isn't asked that round again.

The log holds your prompts and the models' replies, so keep it as private as the conversations themselves. It stays on this computer: Synevyr never sends it anywhere, and it never holds your API keys. When it reaches 16 MiB, Synevyr renames it to `model-calls.previous.jsonl`, replacing the one before, and starts a new file, so it doesn't keep growing. On Windows, a program that keeps the file open can stop that rename. Synevyr then keeps writing to the same file past 16 MiB rather than drop calls, and renames it at the first call after you close that program.

### The daemon log

The daemon log has one line per event: the time in UTC, how serious it is, where in Synevyr it happened, and what happened. Each time Synevyr starts, it writes a line like this first, so you can tell one session from the next:

```text
2026-12-08T09:14:03.120Z INFO synevyr_daemon::daemon_log: Synevyr 0.1.0 started
```

`INFO` marks a change, such as a start. `WARN` means something went wrong and Synevyr carried on. `ERROR` means something needs you. Some lines end with details, each as `name=value`, such as `integration=github`. A character that would break the line or hide text shows as its code instead, such as `\n` for a line break or `\u{202e}` for one that reverses the text after it, so each line reads as it was logged.

A `WARN` line saying Synevyr "could not accept connections" means your computer refused it a connection, such as when it ran out of file handles, the slots a program holds for each open file and connection. Synevyr takes connections again a moment later by itself, so one such line needs nothing from you. If it keeps coming back, quit Synevyr and open it again, and restart your computer if that doesn't help.

The log never holds your prompts, the models' replies, your API keys or the secrets you gave an integration. When a server repeats one of those secrets back, the log shows the secret's name in its place, such as `[GITHUB_TOKEN]`. The app writes the log while it runs Synevyr, and so does `synevyr daemon` when you start Synevyr from a terminal.

When it reaches 4 MiB, Synevyr renames it to `daemon.previous.log`, replacing the one before, and starts a new file. As with the model log, a program on Windows that keeps the file open can stop that rename until you close it. If Synevyr has more to write than your disk takes in time, it leaves lines out rather than slow down your work, then adds a line saying how many it left out.

## Build the installers yourself

The installers come from the Synevyr repository. Building them is the one part that uses a terminal. You need Rust, installed with [rustup](https://rustup.rs), Node.js, the system libraries Tauri lists for your computer in its [prerequisites](https://v2.tauri.app/start/prerequisites/) (on Linux that includes `libayatana-appindicator3-dev` for the tray icon), and the Tauri command line tool:

```sh
cargo install tauri-cli --version 2.13.0 --locked
```

Then, from the repository's `crates/app` folder:

```sh
cargo tauri build
```

The installers land in the `target/release/bundle` folder at the top of the repository, not inside `crates/app`. Each system builds its own: a Mac can't build the Windows or Linux installers. On a Mac, add the targets for both kinds of Mac once with `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, then build with `cargo tauri build --target universal-apple-darwin` for one app that runs on both kinds of Mac. It lands in `target/universal-apple-darwin/release/bundle`.

A Mac app you build this way isn't signed with Carpathian's certificate or checked by Apple, so another Mac you copy it to asks you to allow it first: open **System Settings**, go to **Privacy & Security**, and select **Open Anyway** next to Synevyr. The copy in Carpathian's store is built with `cargo xtask release`, which signs it and has Apple check it.

## Watch your changes live

To see a change while you make it, quit any Synevyr that's open (from its icon in the menu bar or tray), then run this from the repository's `crates/app` folder:

```sh
cargo tauri dev
```

Synevyr opens straight from the repository. Save a screen's file under `console/src` and the window shows the change at once, without reopening. Save a Rust file and the app rebuilds and reopens by itself. Only one Synevyr runs at a time, which is why the installed one has to be closed first: with it open, the new one would hand over to it.

## Keywords

Synevyr app, desktop app, install, installer, download, Carpathian store, carpathian.ai/apps/synevyr, dmg, setup.exe, msi, deb, rpm, AppImage, universal, Apple silicon, Intel, ARM, macOS 11, Big Sur, signed, notarized, Developer ID, Open Anyway, Run anyway, cargo xtask release, window, dark window, dark title bar, light mode, menu bar, tray, close the window, keep running, open at login, quit, waiting approval after quitting, Tauri, console, home, approvals, runs, agents, connections, integrations, MCP servers, login shell, shell read again, .zshrc, try again without quitting, program not found, fix PATH, Choose File, full path, variable not set, variable not text, variable given twice, refresh an integration, delete waits, settings, Library, Playbooks, playbook, Playbook picker, role, Toolkit, Skills, skill, Memories, memory, suggestions waiting, Memories count, tools, tool call card, approve a tool call, decline, No tools, connect a provider, API key, keychain, models, chat, chat with a model, Past Chats, chat history, saved chats, open a past chat, delete a chat, chat.list, chat.get, chat.delete, new chat, conversation, stream, stop, cancel, logs, Logs card, Open Folder, file manager, model log, model-calls.jsonl, daemon log, daemon.log, daemon.previous.log, warnings, errors, resumed, thinking, reasoning, DeepSeek, prompts, replies, debugging, disconnect, cargo tauri build, cargo tauri dev, live changes, hot reload, cargo xtask console, can't start, couldn't start, startup error, message box, folder permissions, private folder, already running, permission denied, exit code, login items, Open at login unavailable, WebView2, WebView2 download, Evergreen runtime, repair WebView2, Installed apps, Apps & features, install again, CA certificates, ca-certificates, secure connections, home folder, socket, socket path too long, pipe, restart your computer, Approvals count, Memories count, keyboard focus, disconnect focus, Cancel focus, Cancel in place, double click, double click on Disconnect, hidden characters in replies, U+202E, line breaks, Windows line endings, Open at login loading, could not accept connections, file handles, WARN, blue reply bubble, Copy Reply, copy a reply, working dots, reduce motion, no placeholder, Send and Stop, double click on Send, empty pages, No runs yet, add button at the top, Settings rows, Synevyr Service, Inside this app, On its own, workspaces, run code, steer a run, approve and let it run, send an instruction, goal met, categories, Open at login name, Access, Carpathian account, access levels
