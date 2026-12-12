# Function index

Every public function in `crates/`, by file. `cargo xtask index` generates this file from the source, so never edit it by hand: `cargo xtask check` fails when it doesn't match.

## `crates/app/src/backend/accounts.rs`

- `Backend::connect_turn_on`: Turns remote connect on with a second sign-in. `on_url` gets the page to open in the browser; the window's Stop for `request`, or `abandon` resolving, cancels it.
- `Backend::connect_status`: Where remote connect stands.
- `Backend::connect_turn_off`: Turns remote connect off and forgets every paired browser.
- `Backend::connect_pair_decide`: Pairs the browser asking as `pairing_id`, or turns it away.
- `Backend::connect_unpair`: Forgets the paired browser `peer`.
- `Backend::connect_models`: Adds Carpathian's models to the model list, or takes them out.
- `Backend::account_status`: Whether a Carpathian account is signed in, and whose.
- `Backend::sign_in`: Signs in to Carpathian. `on_url` gets the page to open in the browser; the window's Stop for `request`, or `abandon` resolving, cancels the sign-in.
- `Backend::sign_out`: Signs out, and ends the sign-in at Carpathian when it can be reached.
- `Backend::access`: Every access level, with where the person stands on each.
- `Backend::apply_for_level`: Applies for the level `params` names.
- `Backend::content_status`: Where the download of the playbooks and skills Carpathian sends stands.
- `Backend::refresh_content`: Starts a download of them now, unless one is running, and answers with where it stands.

## `crates/app/src/backend/chats.rs`

- `Backend::chats`: The chats saved in the workspace with id `workspace`, newest first.
- `Backend::chat`: Saved chat `id` with every message in it.
- `Backend::delete_chat`: Deletes saved chat `id`.

## `crates/app/src/backend/integrations.rs`

- `Backend::integrations`: Every integration with its tools.
- `Backend::add_integration`: Prepares the params `params` resolves to, then connects the server they name, handing each stage to `on_stage` as it starts, until it's kept or [`Self::cancel`] is called with the same `request`. The stop is listened for first, so a cancel sent while the params are prepared ends the add at once, before the daemon hears of it or starts a program.
- `Backend::refresh_integration`: Connects to the integration `name`'s server afresh and takes the tools it offers now, handing each stage to `on_stage`, until it's done or [`Self::cancel`] is called with the same `request`, which keeps the tools it had.
- `Backend::remove_integration`: Disconnects an integration no saved playbook offers a tool of, and deletes its tools.

## `crates/app/src/backend/runs.rs`

- `Backend::start_playbook_run`: Starts a run of a playbook's Plays, or of one, as `params` asks, with this app as its controller.
- `Backend::runs`: The most recent runs of `playbook`, or of every playbook, in workspace `workspace`, or in every workspace, newest first.
- `Backend::run`: Run `run` with every step.
- `Backend::watch_run`: Passes run `run` to `on_change` now and on every change until it finishes or waits, or until [`Self::cancel`] is called with the same `request`.
- `Backend::decide_run`: Decides what the run waits on as `params` asks, with `standing` letting the run's later G2 calls of the waiting call's tool run without asking.
- `Backend::steer_run`: Sends run `run`'s model `instruction`. `on_queued` gets the run once the daemon has queued it, and the call answers once the model reads it. [`Self::cancel`] with the same `request` takes the instruction back, unless the model already has it.
- `Backend::cancel_run`: Stops run `run`. A finished run is left as it is.
- `Backend::delete_run`: Deletes finished run `run` and its steps.
- `Backend::clear_runs`: Deletes every finished run in workspace `workspace`. Runs still going stay.

## `crates/app/src/backend/suggestions.rs`

- `Backend::suggest`: Asks a model to review the playbook, with the run `params` names, and returns the suggestion it recorded, or stops asking when [`Self::cancel`] gets the same `request`.
- `Backend::suggestions`: The suggestions waiting for a person, newest first, for `playbook` or every one.
- `Backend::keep_suggestion`: Applies suggestion `id` and returns its playbook as saved.
- `Backend::discard_suggestion`: Discards suggestion `id`.

## `crates/app/src/backend/workflows.rs`

- `Backend::workflows`: Every workflow in the workspace with id `workspace`, by name.
- `Backend::save_workflow`: Saves a workflow, or edits the saved one `params.replaces` names.
- `Backend::remove_workflow`: Deletes the workflow `params` names. Its runs stay in the history.
- `Backend::start_workflow_run`: Starts a run of a workflow, as `params` asks, with this app as its controller.

## `crates/app/src/backend/workspaces.rs`

- `Backend::create_workspace`: Makes the workspace `params` describes, with its folder.
- `Backend::workspaces`: Every workspace by name, with how much each holds.
- `Backend::rename_workspace`: Gives the workspace `params` names its new name.
- `Backend::switch_skill`: Turns the skill `params` names off in its workspace, or back on.
- `Backend::remove_workspace`: Removes the workspace `params` names and deletes its folder.
- `Backend::workspace_files`: The files in the workspace `params` names.
- `Backend::read_workspace_file`: The text of the workspace file `params` names.
- `Backend::save_workspace_file`: Saves text to the workspace file `params` names.
- `Backend::make_workspace_path`: Makes the empty file or folder `params` names.
- `Backend::move_workspace_path`: Moves or renames the file or folder `params` names.
- `Backend::delete_workspace_file`: Deletes the workspace file or folder `params` names.
- `Backend::clear_workspace`: Deletes every file in the workspace `params` names, leaving it as it was when made.

## `crates/app/src/backend.rs`

- `Backend::start`: Uses the daemon already serving `home`, or starts one in this process with `secrets` as its key store, running code on `python`.
- `Backend::runs_its_own_daemon`: Whether this app started the daemon it uses.
- `Backend::shut_down`: Stops the daemon this app started, if it started one, once its connections close.
- `Backend::status`: (no doc comment)
- `Backend::catalog`: (no doc comment)
- `Backend::providers`: (no doc comment)
- `Backend::add_provider`: (no doc comment)
- `Backend::remove_provider`: (no doc comment)
- `Backend::models`: (no doc comment)
- `Backend::ask`: Streams the answer to `params` through `on_piece` until it ends or [`Self::cancel`] is called with the same `request`. Each tool call the model makes goes to `on_call` every time it changes. A call that waits stays waiting until [`Self::decide_call`] decides it from any connection; cancelling the answer takes it out of the wait unrun.
- `Backend::tools`: Every tool models can call, with the grade each runs at.
- `Backend::grade_tool`: Sets the grade `tool` runs at, from its floor up to G3.
- `Backend::auto_tool`: Puts `tool` on Auto, so its calls run without asking at any grade, or takes it off.
- `Backend::decide_call`: Runs or declines a waiting tool call, from a chat or a run, as `params` asks.
- `Backend::playbooks`: Every playbook, by name.
- `Backend::save_playbook`: Saves a playbook, or edits the saved one `params.replaces` names.
- `Backend::copy_playbook`: Copies a playbook into a workspace, or into the Playbook Library.
- `Backend::update_playbook`: Brings a workspace playbook up to date with the Playbook Library playbook it copies.
- `Backend::remove_playbook`: Deletes a playbook no workflow's box runs.
- `Backend::skills`: Every skill, by name.
- `Backend::save_skill`: Saves a skill, or edits the saved one `params.replaces` names.
- `Backend::remove_skill`: Deletes a skill no playbook includes.
- `Backend::memories`: The memories `filter` picks, newest first.
- `Backend::keep_memory`: Keeps a suggested memory, or edits a kept one, with the text `params` gives if any.
- `Backend::write_memory`: Saves a kept memory the user wrote, for one workspace or the platform.
- `Backend::promote_memory`: Makes memory `id` a platform memory.
- `Backend::remove_memory`: Discards a suggested memory or forgets a kept one.
- `Backend::cancel`: Stops the answer, watch, instruction or integration stream for `request`. The window's Stop can reach the app before the request it stops does, so a request with no stream yet is stopped as soon as its stream starts.

## `crates/app/src/commands/accounts.rs`

- `account_status`: (no doc comment)
- `sign_in`: Signs in to Carpathian: opens its sign-in page in the user's browser, off the main thread, and waits until the browser sends them back. The window's Stop for `request` cancels it, and so does a browser that won't open, which the error then names.
- `turn_on_remote_connect`: Turns remote connect on: a second sign-in, through the user's browser as [`sign_in`] is, that lets this computer join the person's Carpathian organization.
- `remote_connect`: Where remote connect stands: on or off, its organization, paired browsers and browsers asking to pair.
- `turn_off_remote_connect`: (no doc comment)
- `decide_pairing`: Pairs the browser asking as `pairing` when `accept`, after the person checked its code, or turns it away.
- `unpair_browser`: (no doc comment)
- `carpathian_models`: Adds Carpathian's models to the model list when `on`, or takes them out.
- `sign_out`: (no doc comment)
- `access`: Every access level, with where the person stands on each, for the Access page.
- `apply_for_level`: (no doc comment)
- `content_status`: Where the download of the playbooks and skills Carpathian sends stands, for the Carpathian Account card and the sidebar.
- `check_content`: Check Now on the Carpathian Account card: starts a download unless one is running.
- `open_acceptable_use_policy`: Opens Carpathian's acceptable-use policy, which the application form links to, in the user's browser. The window can't name the address, so it can't have this open any other.
- `open_carpathian_sign_up`: Opens Carpathian's sign-up page, which the account card links to, in the user's browser. The window can't name the address, so it can't have this open any other.

## `crates/app/src/commands/chats.rs`

- `chats`: The chats saved in the workspace with id `workspace`, newest first.
- `chat`: Saved chat `id` with every message in it.
- `delete_chat`: Deletes saved chat `id`.

## `crates/app/src/commands/improvements.rs`

- `suggest_playbook`: Asks a model to review `playbook`, and the finished `run` that used it when the window names one, and returns what it suggests. Cancelling `request` stops the model's answer.
- `suggestions`: The suggestions waiting on `playbook`, or on every playbook, newest first.
- `keep_suggestion`: Applies suggestion `id`, which a person pressed Keep on, and returns its playbook.
- `discard_suggestion`: Discards suggestion `id`.

## `crates/app/src/commands/integrations.rs`

- `integrations`: Every integration with its tools, for the Integrations screen.
- `add_integration`: Connects the server `integration` names and keeps it once its tools are listed. Each stage goes to `on_stage` as it starts, and [`super::cancel`] with the same `request` stops the add, keeping nothing.
- `refresh_integration`: Connects to the integration `name`'s server afresh and takes the tools it offers now, each stage going to `on_stage`. [`super::cancel`] with the same `request` stops it, and the integration keeps the tools it had.
- `remove_integration`: Disconnects an integration and deletes its tools. One whose tools a saved playbook offers stays, and the error names the playbooks.
- `pick_program`: Asks the system's file picker for a local server's program, over `window`, and gives its full path, or `None` when the user closes the picker.

## `crates/app/src/commands/library.rs`

- `copy_playbook`: Copies the playbook `name` as a new one called `copy`, into the workspace `workspace` names, or into the Playbook Library when there's none.
- `update_playbook`: Brings the workspace playbook `name` up to date with the Playbook Library playbook it copies.

## `crates/app/src/commands/logs.rs`

- `open_logs_folder`: Opens the home folder, where both logs live, in the system's file manager. The window can't name the folder, so it can't have this command open any other. The call waits on the system, so it runs off the main thread and the window keeps responding meanwhile.

## `crates/app/src/commands/runs.rs`

- `run_playbook`: Starts a run of a playbook's Plays in order, or of the one Play `run.play` names, in the workspace `run.workspace` names. With `run.max_turns`, from 1 to 64, each model Play works toward its goal for up to that many turns; without it, each answers once.
- `runs`: The most recent runs of `playbook`, or of every playbook, in workspace `workspace`, or in every workspace, newest first.
- `run`: Run `run` with every step.
- `watch_run`: Sends run `run` to `on_change` now and on every change until it finishes or waits, or until the window cancels `request`.
- `approve_run`: Decides what run `run` waits on. `standing`, which the window may leave out, also lets the run's later G2 calls of the waiting call's tool run without asking.
- `steer_run`: Sends run `run`'s model `instruction`, which it reads as its next turn starts. The run goes to `on_queued` once the daemon has queued the instruction, and the command answers once the model reads it. Cancelling `request` takes the instruction back, unless the model has it.
- `cancel_run`: Stops run `run`. A finished run is left as it is.
- `delete_run`: Deletes finished run `run` and its steps. A run still going or waiting stays.
- `clear_runs`: Deletes every finished run in workspace `workspace`. Runs still going stay.

## `crates/app/src/commands/workflows.rs`

- `workflows`: Every workflow in the workspace with id `workspace`, by name.
- `save_workflow`: Saves the workflow the canvas holds. The console sends it as `save`, with `replaces` naming the saved workflow it edits, so an edit or a rename never saves a second one.
- `remove_workflow`: Deletes the workflow `name` in the workspace with id `workspace`.
- `run_workflow`: Starts a run of a workflow. With `run.automatic`, every box runs without stopping: waits pass and a You Decide rule takes the first arrow that matches.

## `crates/app/src/commands/workspaces.rs`

- `create_workspace`: (no doc comment)
- `workspaces`: (no doc comment)
- `rename_workspace`: (no doc comment)
- `remove_workspace`: (no doc comment)
- `switch_skill`: (no doc comment)
- `workspace_files`: (no doc comment)
- `read_workspace_file`: (no doc comment)
- `save_workspace_file`: (no doc comment)
- `make_workspace_path`: (no doc comment)
- `move_workspace_path`: (no doc comment)
- `delete_workspace_file`: (no doc comment)
- `clear_workspace`: (no doc comment)
- `open_workspace_folder`: Opens the folder of the workspace with id `workspace` in the system's file manager. The window names a workspace, never a folder, so it can open no folder the daemon doesn't list. The call waits on the system, so it runs off the main thread and the window keeps responding meanwhile.

## `crates/app/src/commands.rs`

- `status`: (no doc comment)
- `runs_its_own_daemon`: Whether the daemon runs inside this app, and so stops when the app quits.
- `opens_at_login`: Whether Synevyr opens in the background when the user logs in. Without a launcher it fails with why, and Settings shows that under the switch, which stays off and disabled.
- `set_opens_at_login`: Turns opening at login on or off.
- `quit`: Quits the app, which stops the daemon too when the app runs its own.
- `open_synevyr_page`: Opens Synevyr's page in the user's default browser, never in the app's window. The window can't name the address, so it can't have this command open any other.
- `catalog`: (no doc comment)
- `providers`: (no doc comment)
- `add_provider`: (no doc comment)
- `remove_provider`: (no doc comment)
- `models`: (no doc comment)
- `ask`: Answers `question`, the chat so far, taking on the playbook it names, if any. The text streams to `on_delta` and each tool call change to `on_call`; the window decides a waiting call with [`decide_call`].
- `tools`: Every tool a model can call, with its grade and floor, for the Toolkit.
- `grade_tool`: Sets the grade `tool` runs at, from its floor up to G3.
- `auto_tool`: Puts `tool` on Auto, so its calls run without asking at any grade, or takes it off.
- `decide_call`: Runs or declines a tool call waiting in a chat or a run. `standing`, which the window may leave out, also lets the later G2 calls of the same tool in that chat or run go without asking.
- `playbooks`: Every playbook, for the Playbooks screen, the picker in Chat and the Plays editor.
- `save_playbook`: Saves the playbook the editor holds. The console sends it as `spec`, with `replaces` naming the saved playbook it edits, so an edit or a rename never saves a second playbook, and `workspace` naming the workspace a new one goes in.
- `remove_playbook`: Deletes a playbook. A playbook a workflow's box runs stays, and the error names the workflows.
- `skills`: Every skill, for the Skills screen and the skill picker in the playbook editor.
- `save_skill`: Saves the skill the editor holds, sent as `spec` with `replaces` naming the saved skill it edits. A rename carries over to every playbook that includes the skill.
- `remove_skill`: Deletes a skill. A skill a playbook includes stays, and the error names the playbooks.
- `memories`: The workspace memories of `workspace`, the platform memories when `platform` is true, or both, suggested, kept or both, newest first. Each filter left out lists more.
- `keep_memory`: Keeps memory `id`, as written or with `text` in its place. Keeping a kept memory with new text edits it.
- `write_memory`: Saves `text` as a kept workspace memory of `workspace`, or a platform memory when it's left out.
- `promote_memory`: Makes memory `id` a platform memory, which answers in every workspace read.
- `remove_memory`: Discards a suggested memory or forgets a kept one.
- `cancel`: Stops the answer, watch, instruction or integration stream the window started as `request`.

## `crates/app/src/login.rs`

- `follow_this_copy`: Points a login item that's on at this copy of the app. The item keeps the path from when it was turned on, so without this it starts nothing once the app moves or an update renames it.
- `turn_on`: Has the system start this copy of Synevyr when this user signs in.
- `Launcher::available`: The launcher, when the system could build one.
- `launcher`: Builds the login launcher for the copy of the app that's running.

## `crates/app/src/navigation.rs`

- `Console::of_this_build`: The console this build of the app shows, chosen the way Tauri chooses the window's address.
- `guard`: The plugin that keeps the app's windows on `console`. Tauri asks it before each navigation: a page of the console loads, a web page opens in the user's browser instead, and anything else is refused.

## `crates/app/src/picker.rs`

- `pick_program`: Shows the picker over `window` and waits for the user. Gives the full path of the file they chose, or `None` when they closed the picker.
- `pick_program`: Shows the picker over `window` and waits for the user. Gives the full path of the file they chose, or `None` when they closed the picker.

## `crates/app/src/shell.rs`

- `Vars::get`: The value of `name`, if it's set, as the system holds it, valid Unicode or not.
- `Shell::of_this_user`: The shell of the user running the app: their login shell on macOS and Linux when the app wasn't started from a terminal, or else this process's own variables.
- `Shell::login`: The login shell at `shell`, given `limit` to print its variables.
- `Shell::with`: A shell whose variables are `vars`.
- `Shell::vars`: The shell's variables, read the first time they're needed and kept. A login shell that can't start, fails, prints more than [`READ_LIMIT`], or takes longer than its limit, [`SHELL_LIMIT`] for the user's own, leaves this process's own for this use alone, the daemon log says why, and the next use asks it again.
- `Shell::read_again`: Has the next use read the shell again: an add found its program isn't on the `PATH` there, or a variable it needs isn't set there or isn't valid text, and the user may fix their startup files and try again.

## `crates/app/src/startup.rs`

- `started`: Runs the startup `steps` on `app`. When one fails or panics, nothing after it runs, its error goes to `show`, and the answer is false, so the caller can exit with [`FAILED`]. On macOS the steps run inside the system's launch event, where a panic that got out would end the app with no message.
- `show_box`: Shows `message` in a system alert on macOS or a `MessageBoxW` on Windows, titled [`TITLE`], and waits for the user to close it. Neither needs the event loop, so this works on the main thread before the loop starts or inside one of its callbacks.
- `show_box`: Shows `message` in a GTK dialog titled [`TITLE`] and waits for the user to close it. It runs on the main thread, which owns GTK's main context once the window toolkit has started, so the dialog's own loop works before the event loop starts or inside one of its callbacks. With no display for GTK to start on, nothing shows.

## `crates/app/src/tray.rs`

- `place_icon`: Gives the menu bar or tray icon its menu to open or quit, and its clicks.

## `crates/app/src/window.rs`

- `build_main`: Builds the main window from its entry in `tauri.conf.json`, hidden until [`show`]. The config sets `"create": false`, since Tauri panics inside its own setup when a window it builds won't open, and built here a failure is a startup error the app can show.
- `is_background_launch`: Whether this launch came from the login item, judged by the process arguments. They're read as the system passed them, since an argument that isn't Unicode is no reason to stop.
- `show`: Brings the main window back and to the front.
- `on_run_event`: Hides the main window when it's closed instead of closing it, and on macOS shows it again when the Dock icon is clicked.

## `crates/cli/src/commands/integrations.rs`

- `integrations`: `synevyr integration list`.
- `add_integration`: `synevyr integration add`: connects the server, then names each tool it added.
- `refresh_integration`: `synevyr integration refresh`.
- `remove_integration`: `synevyr integration remove`.

## `crates/cli/src/commands/memories.rs`

- `memories`: `synevyr memory list`: newest first, each memory's text on one line.
- `keep_memory`: `synevyr memory keep`: keeps a suggested memory, or edits a kept one's text.
- `write_memory`: `synevyr memory write`: a memory you write is kept as soon as it's saved.
- `promote_memory`: `synevyr memory promote`: a workspace memory becomes a platform memory.
- `remove_memory`: `synevyr memory remove`.

## `crates/cli/src/commands/playbooks.rs`

- `playbooks`: `synevyr playbook list`: every playbook, or only those in `category`, filed by category.
- `show_playbook`: `synevyr playbook show`: each field on a line of its own, then the instructions below a blank line, since they run to many lines.
- `save_playbook`: `synevyr playbook save`: a new playbook, or an edit of the saved one `params.replaces` names.
- `copy_playbook`: `synevyr playbook copy`: says where the copy went.
- `update_playbook`: `synevyr playbook update`.
- `run_playbook`: `synevyr playbook run`: starts the run and says which one, since it goes on in the daemon. With `every_automatic`, every Play of the playbook runs automatically this time.
- `remove_playbook`: `synevyr playbook remove`.

## `crates/cli/src/commands/skills.rs`

- `skills`: `synevyr skill list`: every skill, or only those in `category`, filed by category.
- `show_skill`: `synevyr skill show`: its name, description and category, then its text below a blank line, since it runs to many lines.
- `save_skill`: `synevyr skill save`: a new skill, or an edit of the saved one `params.replaces` names.
- `remove_skill`: `synevyr skill remove`.

## `crates/cli/src/commands/toolkit.rs`

- `tools`: `synevyr tool list`.
- `grade_tool`: `synevyr tool grade`.
- `auto_tool`: `synevyr tool auto`.
- `decide_call`: `synevyr tool decide`.
- `parse_grade`: Reads `G0` to `G3`, in either case, for `synevyr tool grade`.
- `parse_auto`: Reads `on` or `off`, in either case, for `synevyr tool auto`.
- `terminal_lines`: The lines typed at the terminal from now on, or `None` when standard input is no terminal, so there's nobody to ask.
- `decision`: How `synevyr ask` decides `call`, or `None` when it isn't waiting. The question or notice starts a line of its own, and `cursor` follows it. At a terminal it asks, and the first line typed after the question decides: `y` or `yes` runs the call, anything else declines it. Without one it declines the call and says why.
- `answer_piece`: Prints a piece of the answer from where `cursor` stands, and moves it to where the piece ends.
- `end_line`: Ends the line a piece or a question left open, so what's printed next starts a line of its own.

## `crates/cli/src/commands/workflows.rs`

- `workflows`: `synevyr workflow list`: each workflow in the workspace, by name.
- `show_workflow`: `synevyr workflow show`: the workflow as the JSON `synevyr workflow save` reads.
- `save_workflow`: `synevyr workflow save`: saves the workflow read as JSON from standard input in the workspace `workspace`, editing the saved one `replaces` names.
- `run_workflow`: `synevyr workflow run`: starts the run and says where to follow it.
- `remove_workflow`: `synevyr workflow remove`.

## `crates/cli/src/commands/workspaces.rs`

- `create_workspace`: `synevyr workspace create`: makes the workspace and says where its folder is.
- `workspaces`: `synevyr workspace list`: each workspace by name.
- `rename_workspace`: `synevyr workspace rename`.
- `remove_workspace`: `synevyr workspace remove`, which asks first unless `yes` is set, since it deletes the workspace's folder and every file in it.
- `workspace_files`: `synevyr workspace files`: each file by path, with its size and when it last changed.
- `read_workspace_file`: `synevyr workspace read`: the file's text, or why it can't be shown.
- `save_workspace_file`: `synevyr workspace save`: saves the text read from standard input to the file `params` names.
- `make_workspace_path`: `synevyr workspace make`.
- `move_workspace_path`: `synevyr workspace move`.
- `delete_workspace_file`: `synevyr workspace delete`.
- `clear_workspace`: `synevyr workspace clear`, which asks first unless `yes` is set, since it deletes every file.

## `crates/cli/src/commands.rs`

- `daemon`: `synevyr daemon`: serves until Ctrl-C, writing what goes wrong to the daemon log.
- `status`: `synevyr status`.
- `catalog`: `synevyr provider catalog`.
- `add_provider`: `synevyr provider add`. A hosted platform's key comes from a hidden prompt, or from standard input with `--key-stdin`, never from the command line where `ps` would show it.
- `providers`: `synevyr provider list`.
- `remove_provider`: `synevyr provider remove`.
- `models`: `synevyr models`.
- `ask`: `synevyr ask`: streams the answer, then names the model that gave it. A tool call that waits for a person is asked about at the terminal, or declined when there's none. With a `playbook`, the model takes on that role. Its tools keep files in `workspace`.

## `crates/cli/src/know_how.rs`

- `skill_command`: Runs `synevyr skill`.
- `memory_command`: Runs `synevyr memory`.

## `crates/cli/src/output.rs`

- `line`: Prints one line, as [`shown_line`] shows it.
- `shown_line`: What [`line`] prints for `text`: it, with any character that could hide text shown as its escape, and a newline.
- `piece`: Prints `text` with no newline, such as a question that waits on its line for the answer typed after it, with any character that could hide text shown as its escape.
- `stream_piece`: Prints `text`, the next piece of a streamed answer, as it arrives, with no newline, and any character that could hide text shown as its escape. `after_return` says the piece before ended on a U+000D it held back, which this piece decides, and the result says whether this one holds one back in turn. Once the answer ends or a call breaks into it, [`line`] of `"\r"` shows a U+000D still held back, as its escape.
- `columns`: Prints rows as aligned columns, the first row as the header, each cell as `line` shows it.
- `failure`: Reports the error that stopped the command, with any character that could hide text shown as its escape, then the flag or command that fixes it, when the CLI has one for that error.

## `crates/cli/src/playbook.rs`

- `playbook_command`: Runs `command` against the daemon in `home`.

## `crates/cli/src/workflow.rs`

- `workflow_command`: Runs `synevyr workflow`.

## `crates/cli/src/workspace.rs`

- `workspace_command`: Runs `synevyr workspace`.

## `crates/client/src/client/accounts.rs`

- `Client::account_status`: Who's signed in to Carpathian.
- `Client::sign_in`: Signs in to Carpathian, handing the address the system browser opens to `on_url`, then waiting for the person to finish there. When `cancel` resolves first, the daemon is told to stop waiting.
- `Client::sign_out`: Signs out of Carpathian.
- `Client::access`: Every access level, lowest rank first, with where the person stands in each.
- `Client::apply_for_level`: Sends the application `params` to Carpathian and returns the level, now pending.
- `Client::content_status`: Where the download of the playbooks and skills Carpathian sends stands.
- `Client::refresh_content`: Starts a download of the playbooks and skills Carpathian sends, unless one is running, and answers at once with where it stands.

## `crates/client/src/client/chat.rs`

- `Client::complete`: Sends a conversation to be routed and answered. Each piece of the reply goes to `on_delta` as it arrives. Every tool call that waits for a person is declined, so the model goes on without it; use [`Client::converse`] to decide them. When `cancel` resolves first, the daemon is told to stop, and the call ends with its `CANCELLED` error.
- `Client::converse`: Sends a conversation to be routed and answered, the way [`Client::complete`] does, and shows each tool call the model makes. `on_call` gets every call each time its status changes. For a call that is [`CallStatus::Waiting`], the future it returns is the person's decision: `true` runs the call and `false` declines it. The decision goes to the daemon with `tool.decide` on this connection while the conversation stays open. A decision still pending when its call stops waiting, or when `cancel` resolves, is dropped unsent. A future returned for any other status is dropped too.

## `crates/client/src/client/chat_history.rs`

- `Client::chats`: The chats saved in workspace `workspace`, newest first.
- `Client::chat`: Saved chat `id` with every message in it.
- `Client::delete_chat`: Deletes saved chat `id`.

## `crates/client/src/client/connect.rs`

- `Client::connect_status`: Where remote connect stands, with the pairings waiting and the paired browsers.
- `Client::connect_turn_on`: Turns remote connect on, handing the sign-in address the system browser opens to `on_url`. When `cancel` resolves first, the daemon is told to stop waiting.
- `Client::connect_turn_off`: Turns remote connect off and forgets the paired browsers.
- `Client::connect_pair_decide`: Pairs with the browser in `pairing_id` when `accept`, or declines it.
- `Client::connect_unpair`: Forgets the paired browser `peer`.
- `Client::connect_models`: Turns Carpathian's models on or off.

## `crates/client/src/client/integrations.rs`

- `Client::integrations`: Every integration, with its tools.
- `Client::add_integration`: Connects the server `params` names and keeps it once its tools are listed, handing each stage to `on_stage` as it starts. When `cancel` resolves first, the daemon is told to stop, and nothing is kept.
- `Client::refresh_integration`: Connects to the integration `name`'s server afresh and takes the tools it offers now, handing each stage to `on_stage` as it starts. When `cancel` resolves first, the daemon is told to stop, and the integration keeps the tools it had.
- `Client::remove_integration`: Disconnects the integration `name` and deletes its tools and secrets.

## `crates/client/src/client/memories.rs`

- `Client::memories`: The memories `params` picks: one workspace's workspace memories, the platform memories, both, or every memory, suggested, kept or both, newest first.
- `Client::keep_memory`: Keeps a memory, as it's written or with `params.text` in its place. Keeping a kept memory with new text edits it.
- `Client::write_memory`: Saves a kept memory for a workspace, or for the whole platform without one.
- `Client::promote_memory`: Makes memory `id` a platform memory, so every answer reads it once it's kept.
- `Client::remove_memory`: Discards a suggested memory or forgets a kept one.

## `crates/client/src/client/playbooks.rs`

- `Client::playbooks`: Every playbook, by name.
- `Client::save_playbook`: Saves a playbook: a new one when `params.replaces` is `None`, otherwise an edit of the saved playbook it names, renamed when the names differ.
- `Client::copy_playbook`: Copies a playbook into a workspace, or into the Playbook Library when `params.workspace` is `None`, as a new playbook of the person's own called `params.copy`.
- `Client::update_playbook`: Brings the workspace playbook `name` up to date with the Playbook Library playbook it's a copy of.
- `Client::remove_playbook`: Deletes a playbook no workflow uses, and forgets its memories with it.
- `Client::run_playbook`: Starts a run of a playbook's Plays in order, or of the one Play `params.play` names, with this client as its controller. The run is watched, approved and stopped like any other.

## `crates/client/src/client/runs.rs`

- `Client::runs`: The most recent runs, newest first, of `playbook` or of every playbook, in `workspace` or in any, with every older run of theirs still waiting for approval.
- `Client::run`: One run with every step.
- `Client::watch_run`: Follows run `run`: `on_change` gets the run now and after every change, until it finishes or waits for approval, which is what the call returns. When `cancel` resolves first, the watch stops with `CANCELLED` and the run carries on.
- `Client::approve_run`: Approves, or with `approve` false rejects, the step run `run` is waiting on. When a model step's tool call is what waits, `true` runs the call and `false` declines it.
- `Client::decide_run`: Decides what the run waits on as `params` asks. With `params.standing`, the waiting tool call runs and the run's later G2 calls of the same tool run without asking.
- `Client::steer_run`: Sends run `run`'s model `instruction`, which it reads as its next turn starts. `on_queued` gets the run once the daemon has queued the instruction, and the call answers once the model has it. When `cancel` resolves first, the daemon takes the instruction back unless the model already has it.
- `Client::cancel_run`: Stops run `run`. A finished run is left as it is.
- `Client::delete_run`: Deletes run `run` and everything it recorded, once it has finished.
- `Client::clear_runs`: Deletes every finished run in workspace `workspace`.

## `crates/client/src/client/skills.rs`

- `Client::skills`: Every skill, by name.
- `Client::save_skill`: Saves a skill: a new one when `params.replaces` is `None`, otherwise an edit of the saved skill it names, renamed when the names differ, along with every playbook that includes it.
- `Client::remove_skill`: Deletes a skill and takes it out of every playbook that includes it.
- `Client::switch_skill`: Turns a skill off in one workspace, or back on. A model working there isn't offered a skill turned off.

## `crates/client/src/client/suggestions.rs`

- `Client::suggest`: Asks a model to review a playbook, with a finished run that used it when `params.run` names one, and returns the suggestion it recorded. When `cancel` resolves first, the daemon is told to stop asking.
- `Client::suggestions`: The suggestions waiting for a person, newest first, for one playbook or every one.
- `Client::keep_suggestion`: Applies suggestion `id` to its playbook and returns the playbook as saved.
- `Client::discard_suggestion`: Discards suggestion `id`.

## `crates/client/src/client/tools.rs`

- `Client::tools`: Every tool models can call, with its grade.
- `Client::grade_tool`: Sets the grade of `tool`, which decides whether its calls wait for a person.
- `Client::auto_tool`: Sets `tool` to Auto, so its calls run without asking at any grade, or with `false` takes it off. The daemon takes it only from a client named as the app or the command line, in [`methods::PERSON_CLIENTS`].
- `Client::decide_call`: Decides the tool call `call`, which is waiting for a person: `true` runs it and `false` declines it. Answers once the call has started or been declined.
- `Client::decide_call_with`: Decides the waiting tool call `params.call` as `params` asks. With `params.standing`, the call runs and the later G2 calls of the same tool in its chat answer or run go without asking. Answers once the call has started or been declined.

## `crates/client/src/client/workflows.rs`

- `Client::workflows`: Every workflow in the workspace with id `workspace`, by name.
- `Client::workflow`: One workflow, with its boxes and arrows.
- `Client::save_workflow`: Saves a workflow in its workspace: a new one when `params.replaces` is `None`, otherwise an edit of the saved one it names, renamed when the names differ.
- `Client::remove_workflow`: Deletes a workflow. Its runs stay in the history.
- `Client::run_workflow`: Starts a run of a workflow with this client as its controller. The run is watched, approved and stopped like any other.

## `crates/client/src/client/workspaces.rs`

- `Client::create_workspace`: Makes the workspace `params` describes, with its folder.
- `Client::workspaces`: Every workspace by name, with its folder and how much it holds.
- `Client::rename_workspace`: Gives the workspace `params` names its new name.
- `Client::remove_workspace`: Removes the workspace `params` names and deletes its folder.
- `Client::workspace_files`: The files in the workspace `params` names, sorted by path.
- `Client::read_workspace_file`: The file `params` names: its size, and its text when it's text.
- `Client::save_workspace_file`: Saves the text `params` holds to its file, making the file and the folders above it when they aren't there yet.
- `Client::make_workspace_path`: Makes the empty file or folder `params` names.
- `Client::move_workspace_path`: Moves or renames the file or folder `params` names.
- `Client::delete_workspace_file`: Deletes the file `params` names, or the folder there with everything in it.
- `Client::clear_workspace`: Deletes every file and folder in the workspace `params` names.

## `crates/client/src/client.rs`

- `Client::connect`: Connects to the daemon serving `home` and negotiates a protocol version. `client` names this program and its version, such as `synevyr-cli/0.1.0`.
- `Client::over`: Negotiates over an already open stream.
- `Client::version`: The version this connection speaks and the daemon's release.
- `Client::call`: Calls `method` and waits for its result, ignoring notifications meant for other calls.
- `Client::status`: The daemon's version, uptime and provider count.
- `Client::catalog`: Every AI platform the daemon can connect to.
- `Client::add_provider`: Connects a provider.
- `Client::providers`: Every connected provider.
- `Client::remove_provider`: Disconnects a provider and deletes its key.
- `Client::models`: Every model the connected providers offer, asked afresh.

## `crates/client/src/error.rs`

- `ClientError::rpc`: The daemon's error, when the daemon answered with one.
- `ClientError::field`: The JSON Pointer to the param to fix: the one the daemon refused, or the one this crate couldn't prepare, such as `/server/command` for a program it couldn't find, or `/server/env/TOKEN` for a variable `TOKEN` given twice or that the shell has no value for, or `/server/env/MY-TOKEN` for a name no program can read.

## `crates/client/src/local_server.rs`

- `variables`: The variables a local server gets: each `given` with its value, or with the value `lookup` finds for it in the user's shell when it has none.
- `located`: The full path of the program `command` names, as text: itself when it's a full path, from the current folder when it names a folder and `relative` allows it, or else the first match in the folders `path` lists, as the `PATH` variable does. A folder there that isn't a full path, an empty entry included, follows `relative` too: searched from the current folder, or passed over. Each name is tried as Windows' `cmd.exe` tries it with `PATHEXT`, here `extensions`: a name whose extension isn't one of them is tried as given and then with each added, a name with none only with each added, and a name ending in a period only as given. A path that no file matches is kept as given, a relative one made full first, so the daemon's refusal to start it names the path the user meant.
- `pathext`: The extensions this platform tries on a program named without one: those Windows' `PATHEXT` lists, and none elsewhere or when it's unset.

## `crates/client/src/transport.rs`

- `open`: Connects to the daemon listening at `endpoint`.

## `crates/daemon/src/access.rs`

- `Ladder::proposed`: The ladder Synevyr gates with until Carpathian's own arrives: [`PROPOSED`].
- `Ladder::checked`: `levels` as a ladder, sorted by rank.
- `Ladder::levels`: Every level, lowest rank first.
- `Ladder::find`: The level with id `id`.
- `Ladder::gate`: The level a playbook in `category` needs: the lowest-ranked one granting it, or `None` when no level names it or the one that does is open.
- `Ladder::grants`: Whether `decisions` grant `level`: it's open, or Carpathian approved it or a level ranked above it.
- `Ladder::infos`: Every level with the person's status in it at `now`, lowest rank first.
- `fresh`: Whether entitlements fetched at `fetched` are still trusted at `now`.
- `trusted`: Whether levels Carpathian confirmed at `confirmed` still hold at `now`: within [`OFFLINE_GRACE`] of it.
- `closes_at`: When levels Carpathian confirmed at `confirmed` close, in seconds since the Unix epoch, if it can't be reached until then.

## `crates/daemon/src/account/kept.rs`

- `restore`: Takes back the levels kept in the store, if any.
- `save`: Keeps the levels held in the store, or deletes the kept copy when none are held.
- `keep_confirmed`: Asks Carpathian for the levels now and every [`ENTITLEMENT_MAX_AGE`] after, keeping each answer, until the daemon stops.

## `crates/daemon/src/account.rs`

- `Account::new`: An account talking to `carpathian`, keeping its refresh token in `secrets`. It gates with the proposed ladder until Carpathian's own arrives.
- `Account::sign_in`: Signs in through the browser, handing the address to open to `show`, then keeps the refresh token and fetches the levels and entitlements.
- `Account::sign_out`: Signs out: revokes the refresh token when Carpathian lists where, as a best effort, then deletes it and drops everything the sign-in held.
- `Account::signed_in`: Whether a sign-in is kept on this machine. It reads the keychain, never the network.
- `Account::status`: Who's signed in. With a kept sign-in and no fresh account in memory, it asks Carpathian, and answers with what it holds when Carpathian can't be reached.
- `Account::access`: Every level with the person's status in it. Fetches what's older than the maximum age, and answers from memory, marked stale, when Carpathian can't be reached.
- `Account::apply`: Sends `application`, already checked, and returns the level with its new status.
- `Account::level`: The level `id` names, from the ladder in memory.
- `Account::admitted`: Whether the person may see and use a playbook, skill or tool in `category`, sent by Carpathian for the level `level` names or saved on this computer when `level` is `None`. It answers from what the daemon holds, never fetching. Something that needs a level beyond the open ones is admitted while Carpathian confirmed it within [`OFFLINE_GRACE`](crate::access::OFFLINE_GRACE), so being offline hides nothing until that runs out.
- `Account::admit`: Like [`Account::admitted`], but asks Carpathian first when something gated is judged on entitlements past [`OFFLINE_GRACE`](crate::access::OFFLINE_GRACE), or none. Within it, the answer comes from memory and the background refresh asks Carpathian. Something open never waits on Carpathian.
- `Account::content`: The playbooks and skills Carpathian sends for the levels the person holds, or `None` when nothing changed since the revision [`Account::kept`] last noted.
- `Account::kept`: Notes that the content at `revision` is kept, so the next fetch sends it back.
- `Account::refresh`: Asks Carpathian for the entitlements again when they're older than the maximum age and a sign-in is kept, and drops them when no sign-in is kept. A failure to reach Carpathian keeps what's held.
- `Account::confirmed`: The levels and entitlements held and when Carpathian confirmed them, to keep on disk, or `None` when no entitlements are held.
- `Account::restore`: Takes back what Carpathian confirmed at `confirmed`, as kept on disk before a restart. It counts as old, so the next check asks Carpathian. A ladder that no longer checks out leaves the one held.

## `crates/daemon/src/account_admin.rs`

- `status`: Who's signed in.
- `sign_in`: Signs in through the system browser. Sends `account.progress` with the address the app opens, then waits for the person to finish.
- `sign_out`: Signs out, and notes that no content from Carpathian is downloaded.
- `list`: Every level, lowest rank first, with the person's status in each.
- `apply`: Sends an application, after checking it as Carpathian will.
- `admit`: Whether the person may use a playbook, skill or tool in `category`, sent by Carpathian for `level` or saved on this computer when `level` is `None`, asking Carpathian first when what the daemon holds is too old to trust. A caller answers `false` with the same not-found error an unknown name gets, so something hidden can't be told from something missing.
- `require`: Refuses a tool's work in `category` unless the person may use that category, as [`admit`] judges. A model calls tools by category, so there's no name to answer as unknown.
- `require_category`: Refuses saving a playbook or skill under `category` unless the person may use it, as [`admit`] judges.

## `crates/daemon/src/addresses.rs`

- `is_this_machine`: Whether `url` names this machine, where plain HTTP never leaves the computer: `localhost` or a loopback address.

## `crates/daemon/src/carpathian/api.rs`

- `Carpathian::levels`: The levels Carpathian offers, as a ladder.
- `Carpathian::entitlements`: The signed-in person's account and entitlements.
- `Carpathian::apply`: Sends `application`, exactly as given, and returns where it stands.

## `crates/daemon/src/carpathian/apps.rs`

- `Carpathian::register`: Registers this computer with the organization remote connect signed in for.
- `Carpathian::report_protocol`: Tells Carpathian the protocol this computer serves now.
- `Carpathian::remove_app`: Removes this computer from the organization.
- `Carpathian::ai_key`: A new key for Carpathian's AI service, which revokes the one before it.
- `Carpathian::drop_ai_key`: Revokes the AI key, so it stops working.

## `crates/daemon/src/carpathian/content.rs`

- `Carpathian::content`: The content for the levels the person holds, or `None` when `revision` still names it.

## `crates/daemon/src/carpathian/discovery.rs`

- `Carpathian::discover`: The issuer's discovery document, checked.

## `crates/daemon/src/carpathian/pkce.rs`

- `random_token`: A fresh random value from the OS, base64url without padding.
- `challenge`: The S256 challenge for `verifier`: its SHA-256, base64url without padding.

## `crates/daemon/src/carpathian/redirect.rs`

- `Redirect::bind`: Binds a listener on `127.0.0.1` at a port the OS picks.
- `Redirect::uri`: The redirect URI, the same string in the authorization request and the exchange.
- `Redirect::code`: Waits for the one request whose `state` matches, then closes the listener. A request with another path or another `state` is answered with a 404 or a 400 and ignored. `issuer`, when given, must match the request's `iss` (RFC 9207).

## `crates/daemon/src/carpathian/sign_in.rs`

- `Carpathian::sign_in`: Signs in for `scope`: hands the authorization URL to `show`, which sends it to the app, then waits up to [`SIGN_IN_LIMIT`] for the redirect and trades its code for tokens.

## `crates/daemon/src/carpathian/tokens.rs`

- `Carpathian::exchange`: Trades the code `granted` for tokens.
- `Carpathian::refresh`: Trades `refresh` for new tokens. Carpathian spends `refresh` and sends a new one.
- `Carpathian::revoke`: Revokes `refresh` and every access token it issued.

## `crates/daemon/src/carpathian.rs`

- `Issuer::carpathian`: Carpathian, at [`CARPATHIAN_ISSUER`].
- `Issuer::on_this_machine`: An issuer at `http://127.0.0.1:{port}`, such as a test's fake Carpathian.
- `Issuer::as_str`: The issuer's address, exactly as given.
- `Issuer::relay`: The relay's WebSocket address: `wss` for an `https` issuer, and `ws` for a test's loopback one.
- `allowed`: Whether Synevyr sends a code or a token to `url`: `https`, or plain `http` to this machine, which only tests use.
- `Carpathian::new`: A client for `issuer` over `http`.
- `Carpathian::issuer`: The issuer this client talks to.

## `crates/daemon/src/catalog.rs`

- `find`: The preset with `id`.
- `entries`: Every preset as the protocol carries it.

## `crates/daemon/src/chat_history.rs`

- `list`: Lists one workspace's saved chats, newest first.
- `get`: Opens one saved chat with every message in it.
- `delete`: Deletes one saved chat.
- `remember`: Saves the chat `request` asked in, when it names its conversation, with `answer` as its newest message. A chat that answered still answers when the store can't keep it, so a failure here is logged rather than returned.

## `crates/daemon/src/connect/canonical.rs`

- `canonical`: `value` as canonical JSON bytes.

## `crates/daemon/src/connect/envelope.rs`

- `Kind::parse`: The kind `name` names, as the envelope spells it.
- `Kind::name`: The kind as the envelope spells it.
- `Kind::lifetime`: How long an envelope of this kind lives.
- `Outer::new`: A new envelope of `kind` from `from` to `to`, expiring its kind's lifetime after `now`.
- `Outer::timely`: When it expires, if `now` sits inside its kind's lifetime plus [`CLOCK_SLACK`] of it.
- `seal_envelope`: The `envelope` frame carrying `body` from `sender` to the browser or computer whose sealing key is `receiver_box`.
- `open_envelope`: Opens the `envelope` frame `frame` with `receiver`'s sealing key.
- `signed_by`: Whether `body` ends with `sign_key`'s signature over the rest of it.

## `crates/daemon/src/connect/keys.rs`

- `Keys::generate`: New random keys.
- `Keys::from_secret`: The keys kept as `secret` by [`Keys::to_secret`].
- `Keys::to_secret`: The private halves, for the keychain.
- `Keys::sign_key`: The signing key's public half.
- `Keys::box_key`: The sealing key's public half.
- `Keys::sealing`: The private sealing key, to open what's sealed to it.
- `Keys::sign`: The signature over `message`, base64url.
- `verify`: Whether `signature` is `sign_key`'s over `message`, all base64url but the message.
- `is_public_key`: Whether `key` is a public key: 32 bytes in base64url.
- `encode`: `bytes` in base64url without padding.
- `decode`: The bytes `text` holds in base64url without padding.
- `random`: `count` random bytes in base64url.

## `crates/daemon/src/connect/models.rs`

- `set_models`: Turns Carpathian's models on or off. On, it asks Carpathian for the organization's AI key and adds the models it lists. Off, it deletes the key in Carpathian and drops the models.

## `crates/daemon/src/connect/pair.rs`

- `decide`: Sends the person's decision on a pairing whose code they checked, and records the browser as paired when they chose Pair.

## `crates/daemon/src/connect/pairing.rs`

- `commit`: The commitment to `app_nonce`: SHA-256 of the canonical JSON of the pairing, the four keys and the nonce, base64url.
- `code`: The 6-digit code both screens show.
- `decision`: The bytes the computer signs for `decision`, `accept` or `decline`.

## `crates/daemon/src/connect/seal.rs`

- `seal`: Seals `plaintext` to the X25519 public key `receiver`, bound to `aad`.
- `open`: Opens what [`seal`] sealed to `receiver`'s public half.

## `crates/daemon/src/connect/switch.rs`

- `status`: Where remote connect stands now.
- `turn_on`: Turns remote connect on: signs in for an organization, makes this computer's keys, registers it and connects to the relay. Already on, it answers where it stands.
- `turn_off`: Turns remote connect off. Removing the computer and its AI key in Carpathian and revoking the sign-in are each a best effort; the cleanup here happens whatever Carpathian answers. `removed` says Carpathian removed the computer, which the status then shows.
- `unpair`: Forgets the paired browser `peer`.
- `start`: Picks remote connect up where it was: reads the keys, connects to the relay and reads Carpathian's models again. Without its keys, it turns itself off.

## `crates/daemon/src/connect.rs`

- `Connect::new`: Remote connect through `carpathian`, keeping its secrets in `secrets`. It's off until [`start`] finds it was on or the person turns it on.

## `crates/daemon/src/connect_admin.rs`

- `status`: Where remote connect stands.
- `turn_on`: Turns remote connect on, sending `account.progress` with the sign-in address.
- `turn_off`: Turns remote connect off and forgets everything it kept.
- `pair_decide`: Pairs with a browser, or declines it, once the person checked the code.
- `unpair`: Forgets a paired browser.
- `models`: Turns Carpathian's models on or off.

## `crates/daemon/src/connection.rs`

- `serve`: Serves one connection until the client disconnects or `shutdown` fires. Every request still running when the connection ends is cancelled, so a vanished client stops its upstream work.

## `crates/daemon/src/content.rs`

- `Downloads::status`: Where the download stands now.
- `Downloads::forget`: Notes that nothing is downloaded, as after a sign-out.
- `refresh`: Downloads the content and keeps it, when the person is signed in and it changed since the last download, noting where the download stands as it goes. A download already running finishes first. A failure is noted, and what was kept before stays.
- `start`: Starts a download unless one is running, and answers at once with where it stands.
- `keep_fresh`: Refreshes the content now and every [`CONTENT_REFRESH`] after, until the daemon stops.

## `crates/daemon/src/content_admin.rs`

- `status`: Where the download stands.
- `refresh`: Starts a download unless one is running, and answers at once with where it stands.

## `crates/daemon/src/context.rs`

- `send_notification`: Writes a notification to `out`, dropping it when the connection is gone.
- `Shared::endpoint`: The endpoint for a stored provider, with its key read from the keychain.
- `lock`: Locks `mutex`. Every critical section in the daemon is one complete map or value update, so a lock poisoned by a panic still guards consistent data.
- `params`: Reads a method's parameters.
- `result`: Writes a method's result.
- `internal`: A failure the caller can't fix.
- `cancelled`: The request was cancelled before it finished.
- `failed`: A provider call failed, named for the platform.

## `crates/daemon/src/cut.rs`

- `cap_chars`: `text` cut to `limit` characters, and whether it was cut.

## `crates/daemon/src/daemon_log.rs`

- `DaemonLog::install`: Sends what this process logs to the daemon log in `home` from now on, starting with the line that marks the start. Lines wait, up to [`MAX_QUEUED`], until [`Self::start`]. Only the first call in a process installs the log, and later calls return a handle on that one. Each host calls this once, before it binds a daemon, so the log keeps what binding warns about: the `synevyr daemon` command and the desktop app. Starting a daemon doesn't, so a test that starts one never sends the whole test binary's events to a file.
- `DaemonLog::start`: Writes the lines waiting, and each one after. A host calls this once a daemon has made the home folder private, so the log never puts a file in a folder that binding would then refuse for holding files others can open. A handle a later [`Self::install`] returned starts nothing.
- `DaemonLog::flush`: Waits up to [`FLUSH_WAIT`] for every line logged so far to reach the file. A host calls this as it exits, since lines still waiting are lost with the process. Before [`Self::start`] nothing writes them, so it returns at once.

## `crates/daemon/src/engine/workflow.rs`

- `start_workflow`: Starts driving `plan` in the background. The run ends when no arrow is left to follow, a box fails, a person rejects a wait, or it is stopped. A box's run still going then is stopped too.

## `crates/daemon/src/engine.rs`

- `Engine::subscribe`: A receiver of the number of every run that changes from now on.
- `Engine::cancel`: Stops run `id`. Returns `false` when it isn't being driven.
- `Engine::decide`: Delivers a decision to run `id`'s approval step and returns that step's position, or `None` when no step is waiting.
- `Engine::load_run`: Run `id` as stored, with the output its running step has streamed so far, or `None` when there's no such run.
- `start`: Starts driving `plan` in the background, from its step `from`. The run stops when it ends, is cancelled, or the daemon stops. A run waiting for approval when the daemon stops stays waiting, for [`resume`] to pick back up.
- `resume`: Picks back up every run left waiting for a person when the daemon last stopped, so `run.approve`, `tool.decide` and `run.cancel` work on it again. Approved, it goes on from where it waited; rejected, it goes on as a run rejected or declined before the stop would.

## `crates/daemon/src/handlers.rs`

- `dispatch`: Handles one request after the connection has negotiated a version.
- `negotiate`: Agrees on a protocol version, the one call allowed before negotiation. Returns the result and the name the client gave itself.

## `crates/daemon/src/integration_admin/spec.rs`

- `split`: The server `spec` names, as the store keeps it, and its secrets, as the keychain keeps them. An empty key counts as none.

## `crates/daemon/src/integration_admin.rs`

- `add_params`: Reads `integration.add`'s params.
- `list`: Every integration, with its tools at the grade each runs at. Secrets are never listed.
- `add`: Connects a server, lists its tools, and keeps the integration, its secrets in the keychain, only when both work. The client stays open for the tools' first calls.
- `refresh`: Connects to an integration's server afresh and takes the tools it offers now, closing the client it had. A failure keeps the tools it had, and becomes its last error. An integration removed meanwhile keeps nothing the refresh found, even when another was added under its name since.
- `remove`: Disconnects an integration no saved playbook offers a tool of: closes its client, and deletes its tools, their grades and its secrets.

## `crates/daemon/src/integration_secrets.rs`

- `store`: Stores `secrets` as the integration `name`'s. A URL or key `secrets` lacks is deleted, so one an earlier integration of that name left never reaches this one.
- `load`: The secrets the keychain holds for the integration `name`, whose server `row` describes.
- `delete`: Deletes every secret the integration `name`, whose server `row` describes, holds.
- `server`: The server `row` describes, with its `secrets` filled in.
- `blocking`: Runs `work` against the keychain on a blocking thread, since every keychain call blocks. The Carpathian account keeps its refresh token through it too.

## `crates/daemon/src/integrations/mcp.rs`

- `McpClient::connect`: Starts or reaches `server` and agrees on a protocol version with it.
- `McpClient::server`: What the server said about itself when the connection was made.
- `McpClient::list_tools`: Every tool the server offers, following its pages to the end. A tool whose schema is broken is left out and logged, so one bad tool doesn't hide the rest. Cancelling `cancel`, or dropping the future, stops waiting and tells the server to stop.
- `McpClient::call_tool`: Calls the tool `name` with `arguments`. Cancelling `cancel`, or dropping the future, stops waiting and tells the server to stop.
- `McpClient::close`: Ends the connection: closes a local server's stdin, waits [`super::CLOSE_GRACE`] for it to exit, then kills its process group or job; or ends a remote server's session.

## `crates/daemon/src/integrations/scrubber.rs`

- `Scrubber::new`: A scrubber for `server`'s secrets. Each one is blanked as [`Secret::blank`] blanks a provider's key, so one too short to be a secret stays.
- `Scrubber::scrub`: `text` with every secret blanked out.
- `Scrubber::scrub_value`: `value` with every secret blanked out of each string and field name in it.
- `Scrubber::excerpt`: The start of `text`, words a server sent, safe to show: every secret blanked out, then cut to a readable length as [`Secret::excerpt`] cuts.
- `Scrubber::scrub_start`: `text`, the start of a longer text cut off at its end, with every secret blanked out. A cut through a secret leaves its start, which no blanking finds, so an ending that starts a secret is dropped first.

## `crates/daemon/src/integrations/tools.rs`

- `check_tool`: Checks a tool before Synevyr offers it, whether a server lists it now or the store kept it from an earlier list. A name holding a character that hides or reorders text on screen, or a format or default ignorable character such as a zero-width space or a Hangul filler, is refused, since people read the name where they choose and approve the tool's calls, and could read another name than the one called. So is an input schema that isn't an object. A tag character anywhere in its title, description or input schema is refused too: it draws as nothing while a model reads it, so it can carry instructions no person sees. Bidi and control characters in that text stay, since people see them escaped.
- `log_left_out`: Logs that `server` offered a tool Synevyr left out, and why. The caller blanks the server's secrets out of `reason` first, or passes text the store kept blanked.

## `crates/daemon/src/integrations.rs`

- `McpServer::label`: The short name errors and logs use for this server: the program's file name, or the URL's host. Never the arguments, the environment or the key, which may hold secrets.
- `file_name`: The name a local server goes by wherever it's shown: its program's file name, such as `files-server`, or the whole path when it has none.

## `crates/daemon/src/library.rs`

- `copy`: Copies a playbook the person may use into a workspace, or into the Playbook Library when no workspace is named, under the name `as` holds. The copy is the person's own to change, even when Carpathian sent the playbook it came from. A copy in a workspace of a Library playbook follows that one, and so does a workspace playbook copied into the Library, so the list shows when the Library playbook has changed since.
- `update`: Brings a workspace playbook up to date with the Library playbook it's a copy of: the copy takes that playbook's content and keeps its own name and workspace.

## `crates/daemon/src/listener.rs`

- `Daemon::bind`: [`Self::bind_with`] the Python runtime in the `python` folder beside this program, where the command-line tool's install puts it, signing in with Carpathian.
- `Daemon::bind_with`: Creates the home folder, claims the socket, then opens and migrates the state store, deletes the workspaces of removed playbooks, and picks back up every run left waiting for approval. The socket comes first because opening the store repairs runs left going, which would fail the live runs of a daemon already serving `home`. Code models write runs on `runtime`, loaded the first time code runs. A person signs in with `issuer`, which is [`Issuer::carpathian`] everywhere but tests.
- `Daemon::endpoint`: Where clients connect.
- `Daemon::run`: Serves connections until `shutdown` resolves, then cancels every request and run in flight, waits for each connection and run to record how it ended, closes every integration's server, and removes the socket. A connection the system refuses, as when it runs out of file handles, is logged, and the daemon takes connections again a moment later, so nothing that happens while it serves stops it early.

## `crates/daemon/src/login.rs`

- `Session::expire`: Drops the access token, so the next call refreshes it. For a refusal that isn't an HTTP 401, such as the relay's close code 4001.
- `Login::new`: A sign-in for `scope` through `carpathian`, keeping its refresh token in `secrets` under `entry`.
- `Login::carpathian`: The Carpathian client this sign-in talks to.
- `Login::session`: The session, held until the guard drops so only one refresh runs at a time.
- `Login::sign_in`: Signs in through the browser, handing the address to open to `show`, and keeps the refresh token. Answers with the organization Carpathian chose, if it named one.
- `Login::sign_out`: Signs out: revokes the refresh token when Carpathian lists where, as a best effort, then deletes it and drops the access token.
- `Login::stored`: The refresh token in the keychain, if a sign-in is kept.
- `Login::authorized`: Runs `call` with the access token, and once more with a refreshed one after a 401.
- `Login::access_token`: An access token with more than [`EXPIRY_MARGIN`] left, refreshed when the one held isn't. The new refresh token reaches the keychain before the new access token is used.
- `Login::end`: Ends the sign-in here: deletes the refresh token and drops the access token.

## `crates/daemon/src/memories.rs`

- `list`: The workspace memories of one workspace, the platform memories, both, or every memory, suggested, kept or both, newest first.
- `keep`: Keeps a memory, as it's written or with the text given, so later answers where it applies carry it. Keeping a kept memory with new text edits it.
- `write`: Saves a kept memory a person wrote, for a workspace or for the whole platform.
- `promote`: Makes a workspace memory a platform memory, so every answer reads it once it's kept. A platform memory stays as it is.
- `remove`: Discards a suggested memory or forgets a kept one.

## `crates/daemon/src/model_log.rs`

- `ModelLog::new`: A log at `path`. Lines are written on `tracker`, which the daemon waits for before it exits.
- `ModelLog::begin`: Starts recording a call that sends `messages` to `model` at `provider` for `caller`. Each message is recorded without its echo, which is the provider's data, not what was said.
- `Recording::in_round`: The same recording, as round `round` of an answer that called tools.
- `Recording::resumed`: The same recording, for a round the model answered before a restart with `text`, whose calls this daemon settles. The model isn't asked again, so the round is completed.
- `Recording::push`: Adds a streamed piece to the reply so far.
- `Recording::set_calls`: Records the tools the reply called, as they stand now.
- `Recording::finish`: Records how the call ended, with the error message the caller saw when it failed. The line is written when the recording drops, so the calls the reply made can join it.

## `crates/daemon/src/names.rs`

- `is_valid`: Whether `name` can name a provider or an integration: 1 to 32 characters of `a-z`, `0-9` and `-`, starting with a letter.

## `crates/daemon/src/playbooks.rs`

- `list`: Every playbook the person may use, by name, judged on what the daemon holds and never fetched. One whose level they don't hold, or that Carpathian hasn't confirmed lately, is left out.
- `save`: Checks the playbook and saves it: as an edit of the playbook saved as `replaces`, renaming that one when the names differ, or as a new playbook when there's no `replaces`. An edit keeps a pre-authorization the playbook already held of a tool since raised to G3, which no call at G3 honors, so lowering the grade again brings it back; a new pre-authorization of a tool at G3 is refused.
- `remove`: Deletes a playbook no workflow runs, and forgets its memories with it.
- `usable`: The playbook `name` names, when the person may use it.
- `not_found`: `PLAYBOOK_NOT_FOUND` for `name`, which the param at `field` holds.

## `crates/daemon/src/plays.rs`

- `run`: Starts a run of the playbook's Plays in order, or of the one Play `params` names, with the calling client as its controller, and answers at once. Each Play saved as automatic, or named in `params.automatic`, goes without stopping.

## `crates/daemon/src/provider_admin.rs`

- `add`: Connects a provider: checks the request, probes the provider for its models, then stores the provider and its key. Nothing is stored unless the probe succeeds.
- `list`: Every configured provider.
- `remove`: Disconnects a provider and deletes its key from the keychain.
- `models`: Asks every provider for its models at once and records what each reports. A provider that doesn't answer keeps its last known models and is listed as unreachable.

## `crates/daemon/src/providers/anthropic.rs`

- `models_request`: `GET /v1/models`.
- `complete_request`: `POST /v1/messages`, streaming. System messages become the `system` field, since the API takes instructions there rather than in the conversation. Tools go in `tools` only when the request offers some. The reply may run as long as the model writes, and a model that takes adaptive thinking is asked for it.
- `parse_event`: One streamed event: text from `content_block_delta`, a whole call at the `content_block_stop` of a `tool_use` block, the end at `message_stop`. Every block is kept as it streamed, to send back. Any stop reason or token counts the event carries go into the report.

## `crates/daemon/src/providers/carried.rs`

- `carried`: The echo `session.complete` returns with an answer `provider`'s `model` wrote: the reasoning each round streamed as an OpenAI-format server's `reasoning_content`, `turns` holding the rounds that called tools and `last` the round that answered. `None` when no round streamed any.
- `turn_of`: The turn `message`, from the conversation a client sent, becomes for `provider`'s `model`. An answer with no text is left out, since Anthropic refuses an assistant message with nothing in it. An echo goes on only to the model that wrote it: one from another model, on a message that isn't an answer, or that doesn't read as an echo is dropped.

## `crates/daemon/src/providers/conversation.rs`

- `CallTurn::new`: A turn of `calls` and any `text` around them, as when the conversation is rebuilt from a record. Every wire format renders it from these alone.
- `CallTurn::with_echo`: A turn of `calls` and any `text` around them, with the content the provider sent for it, as kept with the round it came in.

## `crates/daemon/src/providers/error.rs`

- `ProviderError::without_key`: This error with every copy of `endpoint`'s key blanked out and its text cut to a readable length, through [`Secret::excerpt`], since an error's text comes from the provider and some servers echo the key they were sent.

## `crates/daemon/src/providers/gemini.rs`

- `models_request`: `GET /v1beta/models`.
- `parse_models`: The ids of the models that can chat, without the `models/` prefix.
- `complete_request`: `POST /v1beta/models/{model}:streamGenerateContent?alt=sse`. Gemini calls the assistant `model` and takes system messages as `systemInstruction`. Tools go in `tools` only when the request offers some.
- `parse_event`: One streamed chunk: the text of every part of the first candidate but a thought, and each `functionCall` part as a whole call. Every part is kept as it came, to send back, thoughts included. Any finish reason or token counts the chunk carries go into the report.

## `crates/daemon/src/providers/openai.rs`

- `models_request`: `GET /models`.
- `parse_models`: The model ids in a `{"data": [{"id": ...}]}` list.
- `complete_request`: `POST /chat/completions`, streaming, asking for the token counts where the server takes that. Tools go in `tools` only when the request offers some.
- `refuses_tools`: Whether a refusal says the model takes no tools, as Ollama's `400` does.
- `parse_event`: One streamed chunk: text from `choices[0].delta.content`, pieces of calls from its `tool_calls`, or `[DONE]`. The calls go out whole, in index order, when the finish reason arrives. Any finish reason or token counts the chunk carries go into the report, the counts from a last chunk with no choices. Reasoning is kept to send back, never as text.

## `crates/daemon/src/providers/sse.rs`

- `Parser::with_limit`: A parser that refuses an event longer than `limit` bytes.
- `Parser::feed`: Adds `bytes` and returns every event they complete.
- `Parser::last_event_id`: The id of the last event the stream dispatched, which resuming it names in `Last-Event-ID`. `None` when the stream named none, or reset it with an empty id.
- `Parser::retry`: How long the server asked a client to wait before reconnecting, if it said.
- `Parser::restart`: Readies the parser for the stream that resumes this one: drops the bytes and the event the closed connection cut off, and keeps the last event id and the `retry` wait.

## `crates/daemon/src/providers.rs`

- `Completion::into_turn`: The turn this reply adds to the conversation: a message when it only answered, or a turn of calls for their results to follow. A reply with neither text nor calls, such as one that only thought, adds none, since Anthropic refuses an assistant message with nothing in it.
- `Completion::echo`: The reply's content as the provider sent it, when its wire format needs it back.
- `http_client`: The HTTP client every provider call shares, so connections are reused. It never follows a redirect, since a followed redirect carries the key headers to wherever it points, plain `http://` included.
- `list_models`: Asks `endpoint` which models it serves, sorted and without duplicates.
- `complete`: Streams the model's reply to `request`, passing each piece of text to `on_text` as it arrives, and returns the whole reply: its text, the tools it called and what the provider reported about it. Dropping the future closes the connection, which is how a cancelled request stops the provider's work too.

## `crates/daemon/src/router.rs`

- `resolve`: Picks the route for a request naming `requested`, among `providers`, sorted by name.
- `pinned`: The route to `model` at `provider` and nowhere else, for a step picked back up on the model that began it. Like a model named with its provider, it routes even when the provider's last listing missed the model.

## `crates/daemon/src/runs/steer.rs`

- `steer`: Sends `instruction` to run `run`'s model, which reads it as its next turn starts. Sends the run as `run.changed` once the instruction is queued, and answers with the run once the model has it. An instruction sent while the run waits for a person reaches the model once the run goes on. Without a goal, a step whose model has already answered takes one more turn to read it.
- `stand_call`: `tool.decide` with `standing` for call `id` of run `run`: approves the call and lets the run's later G2 calls of the same tool run without asking, as `run.approve` with `standing` does. Answers with the call once it runs, or `None` when there's no such run or the call doesn't wait.

## `crates/daemon/src/runs.rs`

- `list`: The most recent runs, newest first, with every run still waiting for approval however old.
- `get`: One run with every step, including what its running step has streamed so far.
- `watch`: Sends the run as `run.changed` now and on every change, and answers with it once it finishes or waits for approval.
- `approve`: Approves or rejects the step run `run` is waiting on, and answers once the run has moved on: past that step after an approval, finished after a rejection. A workflow's run asking whether to take a path moves past the step either way, since a path not taken ends nothing. A later approval step the run reaches doesn't hold the answer back. A model step waiting on a tool call has the call approved or declined, as `tool.decide` would, and answers once the call is running or declined. With `standing`, the run's later G2 calls of the same tool run without asking.
- `cancel`: Stops run `run`, and answers once it has recorded how it ended. A finished run is left as it is.
- `delete`: Deletes run `run` and everything it recorded, once it has finished.
- `clear`: Deletes every finished run in one workspace. Runs still going or waiting stay.
- `load`: Run `id` with every step, including what its running step has streamed so far.

## `crates/daemon/src/secrets.rs`

- `Secret::new`: Wraps `value`.
- `Secret::expose`: The value, for the one place that sends it to its provider.
- `Secret::excerpt`: The start of `text`, words a server sent, safe to show: every copy of `key` blanked out, then cut to a readable length. Blanking comes first, since a cut through the key would leave its start where no blanking finds it. A key too short to be a secret is a placeholder, and stays.
- `Secret::blank`: `text` with every copy of this secret replaced by `label`. A secret too short to be one is a placeholder, and stays.
- `blank_value`: `value` with each string and field name in it passed through `blank`. The parser stops nesting at 128 levels, which bounds the depth this walks.
- `KeychainStore::for_home`: The keychain entries belonging to `home`.
- `provider_account`: The account a provider's key is stored under.

## `crates/daemon/src/session/chats.rs`

- `Chats::open`: Starts keeping chat `chat`, as its answer starts, in `conversation` when the client named one.
- `Chats::close`: Forgets chat `chat` and its own standing approvals, as its answer ends. Its conversation's approvals stay for the conversation's next answer.
- `Chats::changed`: Notes that `call`, of chat `chat`, changed, so a call that waits can be found by its id and one that stopped waiting can't.
- `Chats::waiting`: The chat whose call `call` waits for a person, with the call, or `None` when no chat's call with that id waits.
- `Chats::grant`: Lets chat `chat`'s later G2 calls of `tool` run without asking, on the standing approval a person gave with call `call`, and the later answers' calls too when the chat belongs to a conversation. `false` when the chat's answer ended, or that call already gave one.
- `Chats::revoke`: Takes back the standing approval given with call `call` of chat `chat`.
- `Chats::standing`: The call whose standing approval lets a G2 call of `tool` in chat `chat` run without asking, counting the call toward that approval's limit, or `None` when none has room.

## `crates/daemon/src/session.rs`

- `complete`: Answers `request`, offering the model the tools, or only its playbook's, and streams the reply as `session.delta` and each change to a call as `session.tool`. A call that needs a person waits for `tool.decide`, unless the playbook pre-authorizes it below G3, or a standing approval given with `tool.decide` in this answer, or in an earlier answer of the conversation `request` names, covers its G2 tool. Cancelling the request drops the provider connection or the running tool, and takes a waiting call out of the gate. A call the request stops goes out once more as [`CallStatus::Stopped`].

## `crates/daemon/src/skills.rs`

- `list`: Every skill the person may use, by name, judged as `playbook.list` judges playbooks.
- `save`: Checks the skill and saves it: as an edit of the skill saved as `replaces`, renaming that one and every playbook's mention of it when the names differ, or as a new skill when there's no `replaces`.
- `remove`: Deletes a skill, taking it out of every playbook that includes it.
- `included`: The skills `names` lists, trimmed and each once, in the order first listed. The store checks each is saved when it saves the playbook, in the same transaction.
- `not_included`: `SKILL_NOT_FOUND` for `skill`, at the first place in `names`, the skills a `playbook.save` listed, that holds it once trimmed.
- `switch`: Handles `skill.switch`: turns a skill off or back on in one workspace. A skill turned off there isn't offered to a model working in it.

## `crates/daemon/src/standing.rs`

- `Grants::give`: Lets later G2 calls of `tool` run on the approval a person gave with call `call`. `false` when that call already gave one, since a call takes one decision.
- `Grants::revoke`: Takes back the approval given with call `call`.
- `Grants::spend`: The call whose approval lets a G2 call of `tool` run without asking, counting the call toward that approval's limit, or `None` when no approval of `tool` has room.
- `only_approval`: `INVALID_PARAMS` at `/standing` for a standing decision that doesn't approve.
- `approve`: Gives the standing approval `grant` gives for the waiting call `waiting`, then approves the call, and answers with it once it runs. Answers `None` when `grant` finds its chat answer or run gone, or the call no longer waits. `revoke` takes the approval back unless the call took the decision, so a decision cancelled before the call takes it, or sent after the call stopped, leaves nothing standing.

## `crates/daemon/src/state/auto.rs`

- `Store::auto_tools`: Every tool a person set to Auto, by name.
- `Store::set_tool_auto`: Sets `tool` to Auto, or with `false` takes it off. Its grade stays as it was.

## `crates/daemon/src/state/carpathian.rs`

- `Store::keep_access`: Keeps `confirmed`, the levels and entitlements as JSON, confirmed at `confirmed_at` seconds since the Unix epoch, in place of what was kept.
- `Store::kept_access`: The levels kept by [`Store::keep_access`] and when Carpathian confirmed them, or `None`.
- `Store::forget_access`: Deletes the levels kept by [`Store::keep_access`], as a sign-out does.
- `Store::carpathian_held`: How many playbooks and skills from Carpathian the store holds, whatever level each came for.
- `Store::keep_carpathian`: Keeps `playbooks` and `skills`, everything Carpathian sends now, in place of what it sent before. One whose name the person's own playbook or skill holds is left out, so Carpathian never overwrites the person's work, and a playbook includes only the skills the store holds. One Carpathian no longer sends is deleted, unless a workflow's box runs the playbook or a playbook includes the skill; it then stays, hidden whenever its level isn't held.

## `crates/daemon/src/state/chats.rs`

- `Store::save_chat`: Saves `chat` over any earlier copy of it. Its title stays the one it was first saved with.
- `Store::chats`: Workspace `workspace`'s chats, newest first.
- `Store::chat`: The chat with id `id` and every message in it, if there is one.
- `Store::delete_chat`: Deletes the chat with id `id`, saying whether there was one.

## `crates/daemon/src/state/connect.rs`

- `Store::connect_row`: The registered app, or `None` while remote connect is off.
- `Store::save_connect`: Keeps `row` as the registered app, in place of any before it.
- `Store::clear_connect`: Forgets the registered app and every paired browser.
- `Store::peers`: Every paired browser, oldest first.
- `Store::add_peer`: Records a browser the person paired, replacing an earlier pairing with it.
- `Store::remove_peer`: Forgets a paired browser. `false` when none had that id.
- `Store::set_connect_models`: Records whether Carpathian's models are in the model list.
- `Store::set_connect_protocol`: Records `protocol` as the version last reported to Carpathian.

## `crates/daemon/src/state/goal_checks.rs`

- `Store::record_goal_check`: Records `check` as the last goal check on step `position` of run `run`.

## `crates/daemon/src/state/integrations.rs`

- `Store::integrations`: Every integration, by name.
- `Store::integration`: The integration called `name`, or `None` when there's none.
- `Store::insert_integration`: Adds `row` with its tools. Returns `false`, having changed nothing, when an integration with that name exists.
- `Store::replace_integration_tools`: Replaces `name`'s tools with `tools` and clears its last error. A tool it no longer offers loses its grade, so one that comes back starts at G3 again, except one named like a built-in tool, whose grade is the built-in's. Returns `false` when there's no integration with that name.
- `Store::set_integration_error`: Records why `name`'s server last failed, or clears it with `None`.
- `Store::remove_integration`: Deletes the integration called `name`, its tools and their grades, unless a saved playbook offers one of the tools it offers now. A tool name a playbook kept after the server stopped offering that tool doesn't count, and neither does a tool named like a built-in one, whose grade and playbooks are the built-in's and stay.
- `Store::forget_integration`: Deletes the integration called `name`, its tools and their grades, whatever offers them, to take back one just inserted.

## `crates/daemon/src/state/memories.rs`

- `Store::memories`: The memories `filter` names, newest first: the workspace memories of its workspace, the platform memories when it asks for them, or every memory when it names neither, in its state or in either.
- `Store::suggest_memory`: Saves `text` as a suggested memory of `workspace`, or of the platform when it's `None`, unless that one already has `most` suggestions waiting.
- `Store::write_memory`: Saves `text` as a kept memory of `workspace`, or of the platform when it's `None`. Returns `None`, having saved nothing, when no workspace has that id.
- `Store::keep_memory`: Keeps memory `id`, with `text` in place of its own when it's given. Returns `None` when no memory has that id.
- `Store::promote_memory`: Makes memory `id` a platform memory, in the state it's in. Returns `None` when no memory has that id.
- `Store::remove_memory`: Discards or forgets memory `id`. Returns `false` when no memory has that id.

## `crates/daemon/src/state/playbooks.rs`

- `Store::playbooks`: Every playbook, by name.
- `Store::playbook`: The playbook called `name`, or `None` when there's none.
- `Store::save_playbook_over`: Saves `spec` as an edit of the playbook saved as `replaces`, renaming it when the names differ, or as a new playbook when `replaces` is `None`, where `placement` puts it. A rename moves every workflow box that runs the playbook, and every run step still to finish, to the new name. Each skill, and each tool in `integrated`, the integration tools the playbook offers, is checked in the same transaction, so a skill removed or renamed meanwhile, or an integration removed meanwhile, refuses the save.
- `Store::remove_playbook`: Deletes the playbook called `name`, unless a box of a workflow runs it.

## `crates/daemon/src/state/plays.rs`

- `Store::start_playbook_run`: Records a run of the playbook `params` names, or of its one Play `params` names, with every step pending. A step runs automatically when its Play is saved that way or `params` names it. Reads the Plays in the same transaction, so an edit since the caller last read them can't start a run of Plays no playbook holds. `setup` says how its model steps work.

## `crates/daemon/src/state/runs/forget.rs`

- `Store::delete_run`: Deletes run `id` and everything it recorded, when it has finished.
- `Store::going_runs`: The id of every run in workspace `workspace` still going or waiting for an approval, however old, for `workspace.remove` to stop before the workspace goes.
- `Store::clear_runs`: Deletes every finished run in workspace `workspace`, with everything each recorded.

## `crates/daemon/src/state/runs/helpers.rs`

- `Store::start_helper_run`: Records `helper` as a run of its step alone, under the playbook of the run that starts it, and returns its summary, or `None` when that run is gone.
- `Store::is_helper`: Whether run `id` is a helper another run's step started.

## `crates/daemon/src/state/runs.rs`

- `Store::begin_step`: Marks step `position` of run `id` as started, `Running` or `Waiting`, and the run with it: waiting while any of its steps waits, which a workflow's run going down two paths at once can do, and running otherwise.
- `Store::step_playbook`: The playbook step `position` of run `id` takes on, or `None` for none. A playbook renamed since the run started is named by its new name.
- `Store::end_step`: Records how step `position` of run `id` ended. A step that finished sets a waiting run back to running, once none of its steps waits; a failed one leaves the run for [`Self::finish_run`] to end.
- `Store::finish_run`: Ends run `id` with `status`, and skips every step it never reached.
- `Store::run_input`: What run `id`'s first step worked on, or `None` when there is no run with that number.
- `Store::run_info`: One run with every step, or `None` when there is no run with that number.
- `Store::runs`: The most recent runs, newest first, of `playbook` or of every playbook, in `workspace` or in any, with every older run of theirs still waiting for approval.
- `Store::waiting_runs`: Every run waiting for approval, oldest first, for the engine to pick back up when the daemon starts. Each starts at its waiting step, whose input is the text it waits on: what the step before it produced, or the run's input when the approval comes first.

## `crates/daemon/src/state/skills.rs`

- `Store::skills`: Every skill, by name.
- `Store::create_skill`: Saves `spec` as a new skill a model made while working in `made_in`, in no playbook. Returns `None`, having changed nothing, when a skill already holds its name.
- `Store::included_skills`: The skills the playbook `playbook` includes, in its order.
- `Store::save_skill_over`: Saves `spec` as an edit of the skill saved as `replaces`, renaming it when the names differ, or as a new skill when `replaces` is `None`. A rename moves every playbook that includes the skill to the new name. Returns `None`, having changed nothing, when a skill other than `replaces` already holds `spec`'s name.
- `Store::skills_off`: The skills `workspace` has turned off, by name, in name order. None for no workspace.
- `Store::switch_skill`: Turns the skill `name` off in `workspace`, or back on when `on`. Either one twice changes nothing.
- `Store::remove_skill`: Deletes the skill called `name`, taking it out of every playbook that includes it. `false` when there's no skill by that name.

## `crates/daemon/src/state/steering.rs`

- `Store::record_steers`: Records `texts`, the instructions a person sent, as read by step `position` of run `run` before round `round`, in order.
- `Store::step_steers`: The instructions step `position` of run `run` read, by the round it read them before, each round's in the order they were sent.

## `crates/daemon/src/state/suggestions.rs`

- `Store::record_suggestion`: Records `draft` as a suggestion waiting for a person. Returns `None` when its playbook was deleted meanwhile.
- `Store::suggestions`: The suggestions waiting for a person, newest first, for `playbook` or every playbook. Returns `None` when `playbook` names no playbook.
- `Store::keep_suggestion`: Applies suggestion `id` to its playbook and deletes it, unless the playbook was saved since the model saw it or a skill it includes isn't saved any more. Each is checked in the same transaction as the change.
- `Store::discard_suggestion`: Deletes suggestion `id`. Returns `false` when there was none.
- `editable_text`: The parts of `playbook` a suggestion may change.

## `crates/daemon/src/state/tools/call_at.rs`

- `CallAt::id`: The call's id, such as `r7-0-1-0`: unique on this machine, since run numbers never repeat, and the same after a restart.
- `CallAt::parse`: Where the call `id` names sits, the reverse of [`Self::id`], or `None` when `id` isn't a run call's id exactly as [`Self::id`] writes it.

## `crates/daemon/src/state/tools.rs`

- `Store::tool_grades`: Every grade a person set away from the one its tool starts at, by tool name.
- `Store::set_tool_grade`: Keeps `grade` for `tool`, or with `None` forgets it, so the tool runs at the grade it starts at.
- `Store::mark_without_tools`: Records that `model` at `provider` refused the tools offered to it. A provider that no longer exists is left alone.
- `Store::models_without_tools`: Every model that refused tools, as its provider and its id there.
- `Store::record_round`: Records round `round` of step `position` of run `run`: the text around its calls, each call as it stands, and any content the provider needs back.
- `Store::update_call`: Records where call `at` stands now, what went back to the model once it finished, and what let it run without asking a person, if anything did. A call that starts waiting puts its step and run in waiting with it; any other change sets them back to running.
- `Store::record_step_tools`: Records `tools`, by the names clients use, as the tools step `position` of run `run` offers its model in every round of its answer.
- `Store::step_tools`: The tools step `position` of run `run` offers its model, by name, as [`Store::record_step_tools`] recorded them; none when it recorded none.
- `Store::step_rounds`: Every round step `position` of run `run` recorded, in order, each with its calls and any content the provider needs back.

## `crates/daemon/src/state/workflows/runs.rs`

- `Store::start_workflow_run`: Records a run of the workflow called `name` in the workspace `setup` names, with no steps yet, and returns its summary with the workflow as saved now, so an edit made since never changes the run. `None` when the workspace holds no such workflow.
- `Store::add_step`: Adds `step` to the end of run `id`, pending, as a step of the workflow's box `at`, and returns its position.
- `Store::record_started_run`: Records that step `position` of run `id` started the run `started` for its playbook.

## `crates/daemon/src/state/workflows.rs`

- `Store::workflows`: Every workflow in workspace `workspace`, by name.
- `Store::workflow`: The workflow called `name` in workspace `workspace`, or `None` when there's none.
- `Store::save_workflow`: Saves `spec` in workspace `workspace` as an edit of the workflow saved as `replaces`, renaming it when the names differ, or as a new workflow when `replaces` is `None`. Its boxes, arrows and rules replace the ones saved before. Runs keep the name they ran with.
- `Store::remove_workflow`: Deletes the workflow called `name` from workspace `workspace`, and says whether there was one. Its runs stay in the history.

## `crates/daemon/src/state/workspaces.rs`

- `Store::create_workspace`: Saves a workspace named `name`, or returns `None` when another one has that name.
- `Store::workspace`: The workspace with id `id`, if there is one.
- `Store::workspaces`: Every workspace by name, with the highest id given so far.
- `Store::rename_workspace`: Gives the workspace with id `id` the name `name`.
- `Store::remove_workspace`: Deletes the workspace with id `id`, with its playbooks, workflows, workspace memories and finished runs, leaving a run still going with no workspace until the store next opens. `workspace.remove` stops them first, so none is left. One of its playbooks that another workspace's workflow runs moves to the Playbook Library instead, so that workflow keeps working. Returns whether there was one.

## `crates/daemon/src/state.rs`

- `Store::open`: Opens the store at `path`, creating it and running every pending migration.
- `Store::in_memory`: A store held in memory, for tests.
- `Store::providers`: Every provider, by name, with its models.
- `Store::insert_provider`: Adds `row` and its models. Returns `false` when a provider with that name exists.
- `Store::replace_models`: Replaces the models `provider` offers. A provider that no longer exists is left alone.
- `Store::remove_provider`: Removes a provider and its models. Returns `false` when there was none by that name.

## `crates/daemon/src/suggestions/review.rs`

- `review_request`: The messages that ask a model to review `reviewed`.
- `suggestion`: The change and the reason the model's `reply` suggests, with each part that would stay as `was` holds it left out. Fails with why when the reply isn't a suggestion the playbook can take.

## `crates/daemon/src/suggestions.rs`

- `suggest`: Asks a model to review the playbook, with the run when one is named, and records what it suggests for a person to keep or discard.
- `review_and_record`: Asks a model to review `playbook`, as `ask` says, and records what it suggests for a person to keep or discard. Both `playbook.suggest` and a run's review step come here.
- `list`: The suggestions waiting for a person, newest first.
- `keep`: Applies the suggestion to its playbook, and answers with the playbook as saved.
- `discard`: Discards the suggestion, leaving its playbook as it is.

## `crates/daemon/src/tool_admin.rs`

- `list`: Every tool models can call, with the grade each runs at, leaving out a tool whose level the person doesn't hold.
- `grade`: Sets the grade a tool's calls run at from now on. A call already made keeps the grade it was made at.
- `auto`: Sets a tool to Auto, so its calls run without asking at any grade, or takes it off. Only a person sets it, so it's taken only from the app and the command line: a model or an agent's harness never puts its own tools on Auto. A call already waiting keeps waiting.
- `found`: The tool `name` names, or `TOOL_NOT_FOUND` pointing at `field`, the param that holds the name.
- `no_tool`: `TOOL_NOT_FOUND` for `name`, which the param at `field` holds.
- `decide`: Approves or declines a call waiting for a person, and answers with it once it's running or declined. With `standing`, the approval also lets the later G2 calls of the same tool in the same chat answer or run go without asking, as [`standing::approve`] does.
- `deliver`: Sends a decision through `decide`, taken out of the gate, and returns the call once it's running or declined, or `None` when its chat or run stopped before it took the decision. Cancelling stops the wait, not the decision.

## `crates/daemon/src/tool_loop/plain.rs`

- `ask_plain`: Asks `model`, or the only model when `None`, once with `messages` and no tools, and returns what it wrote. `caller` is who asked, for the model log.

## `crates/daemon/src/tool_loop.rs`

- `converse`: Answers `ask`, offering the model every tool, or only its playbook's, unless it refused tools before, and reporting to `host` as it goes. The tools offered stay the same in every round. With a turn limit the model is also offered [`synevyr_protocol::methods::GOAL_TOOL`] and goes on until it reports the goal met. A run's step is also offered [`synevyr_protocol::methods::BLOCKED_TOOL`], to stop on a problem it can't get past. `resumed` picks back up a model step whose call waited when the daemon stopped, on the model and with the tools the step started with. Dropping the future drops the provider connection or the running tool.

## `crates/daemon/src/tools/builtin.rs`

- `Builtin::all`: Every tool, by name.
- `Builtin::name`: The name clients and the protocol use.
- `Builtin::floor`: The grade it starts at, the lowest it can be set to. A suggestion, a write to the workspace and a run of code are G1 because each changes only files on this machine, which a person discards in one step, and code runs with no network. A fetch and a command are G2 because a site sees them, as `action-classification.md` section 1.1 grades anything seen outside this machine.
- `Builtin::description`: What it does, in the words a model reads to decide when to call it.
- `Builtin::category`: The category whose level a person needs to use it, or `None` when anyone may.
- `Builtin::model_name`: The name a model calls it by: [`Self::name`] with `_` for `.`, since OpenAI and Anthropic take only letters, digits, `_` and `-` in a tool's name.
- `Builtin::called`: The tool `name` names: the name a model calls it by, or the one clients use. A name one of these answers to is always the built-in's, wherever else it's stored, such as for an integration's tool kept from before the built-in existed.
- `Builtin::input_schema`: The JSON Schema its arguments follow.

## `crates/daemon/src/tools/gate.rs`

- `Gate::wait`: Puts call `call`, of run `run` when it belongs to one, in the gate. Register a call before announcing it waits, so a decision sent the moment it's announced finds it.
- `Gate::take`: Takes call `call` out of the gate, to send it a decision. `None` when it isn't waiting.
- `Gate::take_for_run`: Takes the call run `run` waits on out of the gate, to send it a decision. `None` when none of its calls waits.
- `Waiting::decision`: The decision, once a person sends one, or `None` when the gate dropped the call without one.

## `crates/daemon/src/tools/integrated.rs`

- `named`: The tools of the integration `integration`, made from what its server listed.
- `Connection::new`: `client`, whose server's words go through `scrubber`.
- `Connection::close`: Ends the connection, logging why it couldn't end cleanly.
- `close_client`: Ends `client`'s connection, logging why it couldn't end cleanly with `scrubber`'s secrets blanked out.
- `Integrated::new`: No integrations yet; their secrets are read from `keychain`.
- `Integrated::changing`: Waits until no other integration is being added, refreshed or removed, and holds that until the guard drops. Hold it only to write, never while a server connects.
- `Integrated::load`: Puts every stored integration's tools in place, without starting any server. A stored tool that fails [`integrations::check_tool`] is left out and logged, as a fresh tool list's is. An integration whose tools can't be named keeps none, and says why in its last error.
- `Integrated::install`: Puts `tools` in place as the integration `name`'s, with `connection` as its client when one is open. Returns the slot of the client it had, for [`Self::close`].
- `Integrated::uninstall`: Takes the integration `name`'s tools away, as it's removed, and counts the removal in [`Self::removals`]. Returns the slot of its client, for [`Self::close`].
- `Integrated::removals`: How many times the integration `name` has been removed since the daemon started. A refresh reads it as it begins, and keeps nothing it found once it has changed.
- `Integrated::close`: Closes the client `slot` holds. One a call still uses closes when that call ends, as dropping a client stops a local server.
- `Integrated::close_all`: Takes every integration's tools away and closes every client, all at once.
- `Integrated::find`: The tool `name` names: the name a model calls it by, or the one clients use.
- `Integrated::tools`: Every integration's tools, by integration and then by tool.
- `Integrated::run`: Runs a call of `tool` with `arguments` on its server, connecting first when no client is open, and returns what goes back to the model with the integration's secrets blanked out. Dropping the future stops the call.

## `crates/daemon/src/tools/math.rs`

- `calculate`: The value of `expression`, written the way a calculator shows it.

## `crates/daemon/src/tools/registry.rs`

- `Registry::new`: The built-in tools, with integrations' secrets read from `keychain` and files kept in `workspaces`. Integrations' tools join with [`Integrated::load`].
- `Registry::integrated`: The integrations' tools and clients.
- `Registry::workspaces`: The workspaces files are kept and code runs in.
- `Registry::find`: The tool `name` names: the name a model calls it by, or the one clients use.
- `Registry::infos`: Every tool, by name, at the grade it runs at now, each on Auto or not.
- `Registry::specs`: Every tool as a model is offered it, by the name the model calls it by.
- `Registry::run`: Runs a call of `tool` with `arguments`, where `at` says, and returns what goes back to the model: the tool's output, or why it failed. A tool whose category needs a level the person doesn't hold is refused, through the same check a playbook's run takes. Dropping the future stops the call.
- `Tool::name`: The name clients and the protocol use.
- `Tool::model_name`: The name a model calls it by, which only takes letters, digits, `_` and `-`.
- `Tool::floor`: The lowest grade it can be set to.
- `Tool::category`: The category whose level a person needs to use it, such as Security Testing, or `None` when anyone may.
- `Tool::held`: Whether the person holds the level its category needs, from what the daemon holds, never fetching. A tool they don't hold is left out of the Toolkit and never offered to a model.
- `Tool::start`: The grade it runs at until a person sets another: a built-in tool's floor, and G3 for an integration's.
- `Tool::graded`: The grade its calls run at, given every grade a person set: the one set for it, never below its floor, or else the grade it starts at.
- `Tool::info`: The tool as `tool.list` shows it, at `grade`, and on Auto when `auto` is `true`.
- `Tool::spec`: The tool as a model is offered it.

## `crates/daemon/src/tools/web_fetch/error.rs`

- `FetchError::is_finding`: Whether this is what the site or the network did, such as a host no one can find or a page that didn't load in time, rather than a fetch Synevyr refused to send. It's a finding about the site, so the model hears it as an answer it can note.
- `status_note`: What an error status means and what the model can do about it, such as "The site answered 404 Not Found. The page isn't there; ...", or `None` for a status that isn't an error.

## `crates/daemon/src/tools/web_fetch/guard.rs`

- `NetworkGuard::check`: Whether a fetch may connect to `address`.

## `crates/daemon/src/tools/web_fetch.rs`

- `WebClient::new`: A client that refuses every address `guard` blocks and holds each fetch to `limits`.
- `fetch`: Fetches `request.url`, following redirects, and returns its readable text: HTML turned into text, text formats as sent, and a description for anything else. A page the site sends with an error status, such as 404, is returned the same way with that status. Dropping the future closes the connection and stops reading the page.

## `crates/daemon/src/tools.rs`

- `Preauthorized::allowing`: Pre-authorizes the tools named in `tools`, such as `web.fetch`.
- `Preauthorized::runs_unasked`: Whether a call of `tool` at `grade` runs without asking a person: every call below G2, and a G2 call of a listed tool while fewer than [`MAX_PREAUTHORIZED_CALLS`] of its calls ran so far. A G2 call that runs this way counts toward the limit.

## `crates/daemon/src/workflows.rs`

- `list`: Every workflow in the workspace, by name.
- `get`: One workflow of the workspace, with its boxes and arrows.
- `save`: Checks the workflow and saves it in its workspace: as an edit of the workflow saved as `replaces`, renaming that one when the names differ, or as a new workflow.
- `remove`: Deletes a workflow from its workspace. Its runs stay in the history.
- `run`: Starts a run of the workflow in its workspace, with the calling client as its controller, and answers at once. With `automatic`, every box goes without stopping.

## `crates/daemon/src/workspace_admin.rs`

- `create`: Makes a workspace and its folder.
- `list`: Every workspace by name, with its folder and how much it holds. Deletes the folder of each workspace removed whose folder outlived it.
- `rename`: Gives a workspace a new name.
- `remove`: Stops the workspace's runs still going or waiting, then removes it with its run history and deletes its folder.
- `files`: The files and folders in one workspace, each sorted by path.
- `save`: Saves text to one file, making it and the folders above it when they aren't there yet.
- `make`: Makes one empty file or folder.
- `move_path`: Moves or renames one file or folder.
- `read`: One file's size, and its text up to [`MAX_SHOWN_BYTES`] when it's text.
- `delete`: Deletes one file, or one folder with everything in it.
- `clear`: Deletes every file and folder in one workspace, leaving it as it was when made.

## `crates/daemon/src/workspaces.rs`

- `PythonRuntime::shipped_in`: The archive in the `python` folder of `resources`, the folder Synevyr's installed files sit in, unpacked under `home`'s runtimes folder.
- `PythonRuntime::beside_this_program`: The archive in the `python` folder beside this program, where the command-line tool's install puts it, unpacked under `home`'s runtimes folder. When the program's own path can't be found, code can't run, and a call that runs it says the runtime is missing.
- `PythonRuntime::fetched_into`: The archive `cargo xtask python` fetched into the build folder of the repository at `repo`, unpacked where every test shares it, so no test fetches it and each unpacks it at most once.
- `Workspaces::new`: The workspaces under `root`, running code on `runtime`, which is loaded the first time code runs.
- `Workspaces::folder`: The folder of the workspace with id `id`.
- `Workspaces::of`: The workspace with id `id` and its folder, or `None` when there's no such workspace.
- `Workspaces::every`: Every workspace by name, with its folder. Deletes the folder of each workspace removed whose folder outlived it.
- `Workspaces::create`: Saves a workspace named `name` and makes its folder, or returns `None` when another workspace has that name. When the folder can't be made, the workspace isn't kept.
- `Workspaces::rename`: Gives the workspace with id `id` the name `name`, and its `README.md` the new heading when it still starts with the old one.
- `Workspaces::clear`: Deletes everything in the folder of `row`'s workspace, then lays it out again the way [`Workspaces::create`] does, so it holds a fresh `README.md`, `files/` and `notes/`.
- `Workspaces::remove`: Removes the workspace with id `id` and deletes its folder. Returns whether there was one. A folder that can't be deleted now is deleted the next time the workspaces are listed.
- `Workspaces::python`: The Python runtime, unpacked and compiled the first time it's asked for. A failure is not kept, so the next call tries again.
- `blocking`: Runs `work` on a blocking thread, since every file operation blocks.

## `crates/protocol/src/hidden.rs`

- `hidden`: How `c` can hide text on screen, or `None` when it draws as itself. The joiners U+200C and U+200D and the direction marks U+200E and U+200F draw as themselves: emoji sequences, Arabic, Hebrew and the scripts that join letters need them, and none of them moves or hides another character. So do the zero-width space U+200B and the word joiner U+2060, which mark where a line may or may not break in Thai, Khmer and other scripts written without spaces.
- `is_format_or_ignorable`: Whether `c` is a format character, Unicode category Cf, or default ignorable, Unicode's `Default_Ignorable_Code_Point`. That takes in the zero-width space, the joiners, the word joiner, the byte order mark, the soft hyphen, the bidi marks, the tag characters, the variation selectors, the Hangul fillers and the combining grapheme joiner. Each draws as nothing, as blank space, or as a change to the letter before it, so `read\u{200b}_file` looks like `read_file` on screen while a program sees another name. Prose keeps them, as [`hidden`] does; a name matched character by character is refused with one.

## `crates/protocol/src/home.rs`

- `Home::at`: The home at `root`.
- `Home::discover`: The current user's default home: `~/Library/Application Support/ai.Carpathian.Synevyr` on macOS, `%LOCALAPPDATA%\Carpathian\Synevyr\data` on Windows, `~/.local/share/synevyr` on Linux.
- `Home::root`: The folder itself.
- `Home::state_file`: The state store the daemon owns.
- `Home::model_log`: The model log: one JSON line per model call the daemon makes, holding what was sent and the reply that came back.
- `Home::daemon_log`: The daemon log: one line of plain text for each start, warning and error inside Synevyr. It never holds a prompt, a reply or a secret.
- `Home::workspaces`: The folder holding every workspace the person made, each in a folder named by its id, where models write files and run code.
- `Home::runtimes`: The folder the daemon unpacks the runtimes code runs on into, such as Python's standard library, each checked against its pin before it's unpacked.
- `Home::endpoint`: Where the daemon listens: a socket file on Unix, a named pipe on Windows. The pipe name carries a hash of the home folder, since pipes live in one machine-wide namespace.
- `Home::fingerprint`: A stable hash of the home folder's path, the same on every run and in every SDK.

## `crates/protocol/src/message/code.rs`

- `ErrorCode::name`: The constant's name, as the method index and SDKs spell it.

## `crates/protocol/src/message.rs`

- `RpcError::new`: An error with a code and a message.
- `RpcError::with_data`: The same error, carrying `data` for the client.
- `RpcError::with_field`: An error with `code` that is about one param, naming it so a client can show `message` on that input. `field` is a JSON Pointer (RFC 6901) into the request's params, such as `/name` or `/steps/2/name`, and travels as `data: {"field": "/name"}`.
- `RpcError::invalid_field`: An `INVALID_PARAMS` error that names the one param that is wrong, built with [`RpcError::with_field`].
- `RpcError::field`: The JSON Pointer of the param an error is about, whatever its code, or `None` when the error names no param.
- `Request::new`: A request for `method` with `params`.
- `Notification::new`: A notification for `method` with `params`.
- `Response::ok`: A successful response to `id`.
- `Response::err`: A failed response to `id`, or to an unreadable request when `id` is `None`.
- `Message::parse`: Reads one line off the wire.
- `encode`: One message as a line ready for the wire, newline included.
- `decode`: Reads a method's typed parameters or result out of `value`.
- `to_value`: A method's typed parameters or result as a JSON value.

## `crates/protocol/src/methods/integrations.rs`

- `variable_field`: The JSON Pointer to the variable `name` in `integration.add`'s params, such as `/server/env/TOKEN`, for an error about that variable alone. `name` is escaped as RFC 6901 says, `~` as `~0` and then `/` as `~1`, so a name holding either still points at itself.
- `is_variable`: Whether `name` can name an environment variable on every platform: ASCII letters, digits and underscores, not starting with a digit. `integration.add` refuses any other name at [`variable_field`], and a client checks it first, so a name given alone is refused for what it is before the client looks it up.
- `not_a_variable`: Why `name`, one [`is_variable`] refuses, can't name a variable, as the daemon and each client say it.
- `VariableNames::repeated`: The first of `names` that names the same variable as one before it, as it was given.
- `given_twice`: Why `name`, one [`VariableNames::repeated`] finds, can't be given, as the daemon and each client say it.

## `crates/protocol/src/methods/runs.rs`

- `RunStatus::is_resting`: Whether the run has stopped changing until someone acts: finished, or waiting.

## `crates/protocol/src/methods/tools.rs`

- `is_person_client`: Whether `client`, the name a connection gave in `protocol.version`, is one of [`PERSON_CLIENTS`] at any version. A client names itself, so this tells an agent's harness from the app only while the harness gives its own name.
- `Grade::needs_approval`: Whether a call at this grade waits for a person's approval when nothing pre-authorizes it and its tool isn't on Auto: G2 and G3.
- `Grade::as_str`: The grade as the wire and the command line write it, such as `G2`.

## `crates/protocol/src/pipe.rs`

- `OwnerOnly::new`: Builds the owner-only descriptor.
- `OwnerOnly::as_raw`: The attributes as the raw pointer pipe creation takes. Valid while `self` lives.
- `served_by_current_user`: Whether the process serving `pipe` runs as the same user as this one.

## `crates/protocol/src/python.rs`

- `digest`: The SHA-256 of the file at `path`, in lowercase hex, the way [`SHA256`] is written.

## `crates/protocol/src/version.rs`

- `negotiate`: The version both sides speak, given the versions a peer offers: the newest major both support, at the lower of the two minors. `None` when they share no major.

## `crates/sandbox/src/folder/edit.rs`

- `Folder::make`: Makes an empty file at `path`, or a folder when `folder`, with the folders above it, and gives back its path with the names it matched on disk.
- `Folder::rename`: Moves the file or folder at `from` to `to`, making the folders above `to`, and gives back its new path. Changing only the case of its name renames it.
- `Folder::delete`: Deletes the file at `path`, or the folder there with everything in it. The folder it was in stays, even when it's left empty.

## `crates/sandbox/src/folder.rs`

- `Folder::at`: The folder at `root`, made when first written to, with a workspace's limits.
- `Folder::with_limits`: The same folder held to `limits`.
- `Folder::root`: Its path on this machine.
- `Folder::limits`: The limits it's held to.
- `Folder::create`: Makes the folder when it doesn't exist yet.
- `Folder::files`: Its files and the folders inside it, each sorted by path. A link isn't listed.
- `Folder::usage`: How much it holds.
- `Folder::over_limits`: Which of its limits it's past, in words, or `None` within them all. A program can pass them while it runs, since its writes go straight to the folder; a Python run checks this as it goes and is stopped when it does.
- `Folder::read`: The file at `path`: its size, and its text up to `max_bytes` bytes.
- `Folder::write`: Writes `contents` to the file at `path`, replacing what it held and making the folders it names.
- `Folder::clear`: Deletes every file and folder inside it, keeping the folder itself.

## `crates/sandbox/src/path.rs`

- `split_path`: `path` split into its names, or why it's refused. A `.` part means the same folder and is dropped, so `./notes.txt` is `notes.txt`.
- `same_name`: Whether two names are the same file on a system that ignores case, as macOS and Windows do by default. Linux is held to the same rule, so a workspace behaves alike everywhere.
- `joined`: `parts` joined with `/`, as a path is shown and sent.

## `crates/sandbox/src/python.rs`

- `Python::load`: Unpacks the runtime from `archive` into `runtimes` when it isn't there yet, then compiles it or loads the compiled form kept from an earlier start. The first call takes seconds; call it off the async runtime.
- `Python::home`: The folder the runtime is unpacked in.
- `Python::run`: Runs `source` with `workspace` as its folder, until it ends, runs out of time, pushes the workspace past a limit or `stop` is cancelled.

## `crates/sandbox/src/run/capture.rs`

- `Printed::text`: The bytes as text. Bytes that aren't UTF-8, such as a character the cap cut in half, show as the replacement character.

## `crates/sandbox/src/run.rs`

- `Sandbox::new`: An engine that compiles with Cranelift and interrupts runs by epoch.
- `Sandbox::compile`: Compiles a program from its binary form, or its text form in tests.
- `Sandbox::run`: Runs `module` as a WASI command until it exits, runs out of time or `stop` is cancelled. Dropping the returned future stops the run too.

## `crates/testkit/src/connected.rs`

- `make_workspace`: Makes the workspace a test's chats work in through `client`, and checks it has the id [`WORKSPACE`].
- `carpathian_daemon`: A fresh daemon with the workspace [`WORKSPACE`] that signs in at a new [`FakeCarpathian`], a client of it, and the fake. Bind the daemon to a name such as `_daemon`, not `_`, or it stops at once.
- `connected_daemon`: A fresh daemon with the workspace [`WORKSPACE`], a client of it, and a fake that speaks OpenAI's format, lists `models` and answers with `reply`, added as [`FakeProvider::add_to`] adds one. Bind the daemon to a name such as `_daemon`, not `_`, or it stops at once.
- `connected_daemon_through`: A fresh daemon with the workspace [`WORKSPACE`], a client of it, and `fake` added through the catalog preset `catalog`, under `name` and with `key`, as [`FakeProvider::add_through`] adds one.

## `crates/testkit/src/daemon.rs`

- `TestDaemon::start`: Starts a daemon on a fresh temp home, with no Carpathian to sign in at. It is accepting connections when this returns.
- `TestDaemon::start_with_carpathian`: Starts a daemon on a fresh temp home that signs in at `issuer`, such as a [`crate::FakeCarpathian`]'s.
- `TestDaemon::home`: The home the daemon serves.
- `TestDaemon::secrets`: The in-memory key store the daemon writes to.
- `TestDaemon::client`: A fresh, negotiated connection.
- `TestDaemon::client_named`: A fresh, negotiated connection that names itself `client`, such as `synevyr-app/test` for a method only a person's client may send.
- `TestDaemon::restart`: Stops the daemon and starts a new one on the same home and keys, as a reboot would.
- `TestDaemon::stop`: Stops the daemon and waits for it to finish.
- `TestDaemon::model_log`: Stops the daemon, so every pending line of its model log is written, and returns the log's text, read before the temp home goes.
- `fetched_python`: The Python runtime `cargo xtask python` fetched into this repository's build folder, which every test daemon runs code on.

## `crates/testkit/src/fake_browser.rs`

- `FakeBrowser::new`: A browser Carpathian knows as `id`, with fresh keys.
- `FakeBrowser::id`: The id Carpathian knows the browser by.
- `FakeBrowser::pair`: Asks the registered computer to pair, named `name`, and plays the commit and nonce steps. Returns the 6-digit code the browser shows, after checking the computer's nonce against its commitment.
- `FakeBrowser::decision`: Reads the person's decision on the last pairing from the relay and checks the computer's signature on it. Returns `accept` or `decline`.
- `FakeBrowser::call`: An `envelope` frame calling `method` with `params` on the registered computer, and the envelope's id, which the result names.
- `FakeBrowser::open`: Opens an envelope the computer sent this browser and checks the computer signed it. Returns the outer fields' kind and the sealed body.

## `crates/testkit/src/fake_carpathian/connect.rs`

- `FakeCarpathian::turn_on_connect`: Turns remote connect on for `client`'s daemon, playing the browser when the person allows the sign-in.
- `FakeCarpathian::app`: The computer registered for remote connect, as `GET /apps` would show it.
- `FakeCarpathian::ai_key`: The AI key that works now, if one does.

## `crates/testkit/src/fake_carpathian/content.rs`

- `sample_content`: What the fake sends by default: two Defense Team skills and a playbook that includes one of them and the Basic skill Severity rating, with a model Play and an approval, and a Red Team skill and a playbook with no Plays that includes it, the Defense Team skill Scope check, and the Basic skill Finding write-up.

## `crates/testkit/src/fake_carpathian/relay.rs`

- `FakeCarpathian::wait_for_relay`: Waits until the daemon has opened the relay `count` times in all.
- `FakeCarpathian::relay_send`: Sends `frame` down the open relay connection, as Carpathian passes on what a browser sent.
- `FakeCarpathian::relay_close`: Closes the open relay connection with `code`, such as 4003 for a computer removed in Carpathian.
- `FakeCarpathian::relay_next`: The next frame the daemon sent up the relay.

## `crates/testkit/src/fake_carpathian.rs`

- `FakeCarpathian::start`: Starts the fake with the default [`CarpathianSettings`]: the three-level ladder, an account named Ada Lovelace, and no applications.
- `FakeCarpathian::issuer`: The issuer a daemon signs in at, for [`crate::TestDaemon::start_with_carpathian`].
- `FakeCarpathian::configure`: Changes how the fake behaves from the next request on.
- `FakeCarpathian::approve`: Plays the browser when the person allows the sign-in: checks the authorization URL the daemon sent, issues a code, and sends the redirect to the daemon. Returns the status the daemon answered the redirect with.
- `FakeCarpathian::decline`: Plays the browser when the person declines: sends the redirect with `error=access_denied`. Returns the status the daemon answered with.
- `FakeCarpathian::approve_level`: Approves the person's application for `level`, as Carpathian's staff would.
- `FakeCarpathian::approve_level_until`: Approves the person's application for `level` until `expires_at`, written as Carpathian writes it, such as `2027-01-01T00:00:00.000000Z`.
- `FakeCarpathian::deny_level`: Denies the person's application for `level` with `reason`.
- `FakeCarpathian::sign_in`: Signs `client`'s daemon in, playing the browser when the person allows it.
- `FakeCarpathian::expire_access_tokens`: Ends every access token issued so far, as Carpathian does when one expires before the daemon's clock says so. The next authenticated request gets a 401.
- `FakeCarpathian::end_sign_ins`: Ends every sign-in, as Carpathian does when the person or its staff revoke them. The next refresh gets `invalid_grant`.
- `FakeCarpathian::applications`: Every application body received, oldest first.
- `FakeCarpathian::visits`: Every request received, oldest first.
- `FakeCarpathian::issued`: Every code, access token and refresh token issued, for a test that proves none reaches a reply or a log.
- `FakeCarpathian::assert_no_token`: Fails the test when `shown`, as debug text, holds a code or token this fake issued.
- `FakeCarpathian::revoked`: Every token revoked, oldest first.

## `crates/testkit/src/fake_mcp.rs`

- `ScriptedPeer::connect`: A scripted server and the client's end of its pipe.
- `ScriptedPeer::next`: The next message the client sent, or `None` once the client closed its side.
- `ScriptedPeer::receive`: The next message, which must be a request or notification for `method`.
- `ScriptedPeer::send`: Writes one message.
- `ScriptedPeer::send_raw`: Writes `text` exactly as given, for output that isn't a message.
- `ScriptedPeer::reply`: Answers `request` with `result`.
- `ScriptedPeer::fail`: Answers `request` with an error carrying `code`, `message` and `data`.
- `fake_server_command`: The command that starts this test binary as the fake server. `entry` is the full path of a test that calls [`serve_fake_mcp_if_asked`], such as `integrations::stdio::tests::entry`.
- `serve_fake_mcp_if_asked`: Becomes the fake server and exits, when this process was started by [`fake_server_command`]. Otherwise returns at once, so the entry test passes in a normal run.

## `crates/testkit/src/fake_mcp_http/holds.rs`

- `FakeMcpHttp::hold_tool_calls`: From now on, a modern fake starts the stream of every `tools/call` and sends nothing on it, as a server running a slow tool does, until the client hangs up.
- `FakeMcpHttp::call_held`: Waits until a `tools/call` is being held.
- `FakeMcpHttp::call_dropped`: Waits until the client hangs up on a held `tools/call`: the proof that stopping the call reached the server.

## `crates/testkit/src/fake_mcp_http/listing.rs`

- `FakeMcpHttp::offer_tools`: From now on, a modern fake lists `tools`, each one as `tools/list` gives it, in place of `region` and `broken`.

## `crates/testkit/src/fake_mcp_http.rs`

- `McpVisit::rpc_method`: The JSON-RPC method the body names, or an empty string.
- `FakeMcpHttp::start`: Starts a fake that behaves as `era`.
- `FakeMcpHttp::url`: The server's MCP endpoint.
- `FakeMcpHttp::visits`: Every request received so far, oldest first.
- `FakeMcpHttp::hold_tool_listings`: From now on, a modern fake holds every `tools/list` open without answering, as a server that stops responding does, until [`Self::release_tool_listings`].
- `FakeMcpHttp::listing_held`: Waits until a `tools/list` is being held open.
- `FakeMcpHttp::release_tool_listings`: Answers one `tools/list` held open, as a slow server that answers at last does, and holds none that comes after. A second listing held open at the same time stays held, so a test that holds one listing at a time is the one this releases.
- `FakeMcpHttp::end_session`: Ends a legacy fake's session, as a server that restarted does. From now on a request naming it gets `404 Not Found`, until an `initialize` starts a new one.

## `crates/testkit/src/fake_provider/reply.rs`

- `Reply::six_sevens`: A model working out six sevens: it calls `math_calculate` with `6*7`, then answers "It is 42." once the result comes back.
- `Reply::calls_then_answers`: A model that says nothing first, makes `calls`, each built with [`call`], then streams `answer` in one piece once the results come back.
- `call`: One call for [`Reply::Calls`]: the tool by the name the model sees, with `arguments`.

## `crates/testkit/src/fake_provider.rs`

- `FakeProvider::start`: Starts a fake speaking `wire` that lists `models` and answers completions with `reply`.
- `FakeProvider::closed_address`: An address where nothing listens, for testing an unreachable provider.
- `FakeProvider::base_url`: The address to give `provider.add`, shaped the way each platform's base URL is.
- `FakeProvider::requests`: Every request received so far, oldest first.
- `FakeProvider::completions`: The body of every completion received so far, oldest first. Model listings are left out, since a completion is the only request sent with `POST`.
- `FakeProvider::add_to`: Adds this fake as a provider to the daemon `client` talks to, through the `ollama` preset, with no name and no key.
- `FakeProvider::add_through`: Adds this fake as a provider to the daemon `client` talks to, through the catalog preset `catalog`, under `name` and with `key`. The preset's own name stands in when `name` is `None`.
- `FakeProvider::hung_up`: Waits until a client hangs up on a held reply or model listing: the proof a cancellation reached the provider.
- `FakeProvider::reply_held`: Waits until a [`Reply::Hold`] reply has streamed its pieces and is being held open.
- `FakeProvider::hold_model_listings`: From now on, holds every model listing open without answering until the client hangs up, as a provider that stops responding does.
- `FakeProvider::listing_held`: Waits until a model listing is being held open.
- `FakeProvider::refuse_model_listings`: From now on, answers every model listing with `status` and `body`, as a provider that stops accepting the key it was given does.
- `FakeProvider::refuse_tools`: From now on, refuses every completion that offers tools with `400`, as Ollama refuses tools for a model without tool support, whatever the reply says.
- `FakeProvider::thinks`: From now on, streams `thought` before every reply, the way its wire format streams a model's thinking: OpenAI's `reasoning_content`, as DeepSeek sends it, an Anthropic thinking block signed `sig_thought`, or a Gemini part marked `thought`.
- `FakeProvider::without_tools`: From now on, answers every completion that offers no tools with `reply`, as a model asked once for a verdict or a review answers, while completions that offer tools keep the reply the fake started with.

## `crates/testkit/src/fake_site.rs`

- `Page::ok`: A `200` page of `content_type`.
- `Page::redirect`: A `302` redirect to `location`, which may be relative.
- `Page::status`: An empty answer with `status`.
- `Page::with_header`: This page with one more header. Only a complete page has headers to add to.
- `FakeSite::start`: Starts a site that serves each page under its path, such as `/article`, and answers `404` for any other path.
- `FakeSite::url`: The full URL of `path` on this site, such as `http://127.0.0.1:52100/article`.
- `FakeSite::visits`: Every request received so far, oldest first.

## `crates/testkit/src/http.rs`

- `read_request`: Reads one request. `None` when the client connected and left without sending one.
- `respond`: Writes a complete response with a body of known length.
- `respond_with`: Writes a complete response with these headers and a body of known length.
- `start_stream`: Starts a streamed response whose body ends when the connection closes.
- `until_hang_up`: Waits until the client hangs up on a response it's still waiting on. The client sends nothing more on that connection, so a read ends only when it hangs up.
- `write_head`: Writes a response's status line and headers, saying the connection closes after it.

## `crates/testkit/src/os_text.rs`

- `not_unicode`: An argument or a variable's value no Unicode string can hold, which the system may still pass to a process: a byte UTF-8 never starts with, on macOS and Linux.
- `not_unicode`: An argument or a variable's value no Unicode string can hold, which the system may still pass to a process: half of a UTF-16 pair with no other half, on Windows.

## `crates/testkit/src/outcome.rs`

- `refusal`: The code of the error the daemon refused with, and the param it points at, if any.
- `refusal_with_message`: [`refusal`], with the message the daemon refused with last.
- `at`: What [`refusal`] returns for a refusal with `code` that points at the param `field`.
- `code`: The code of the error the daemon refused with.
- `watched`: Watches run `run` until it rests, finished or waiting for a person, and returns it then.
- `instructions_of`: The system message the playbook `name` opens with while it has no kept memories: its instructions, then each skill it includes under its name.
- `conversed`: Asks with `params` until the answer ends or `cancel` does, deciding every call that waits with `approve`, and returns the answer and each call every time it changed, in order.
- `results_sent`: The content of every tool result in the OpenAI-format completion request `body`, in order.
- `tools_offered`: The name of every tool the OpenAI-format completion request `body` offers, as the model sees it, such as `math_calculate`, in order: none when it offers no tools.
- `assert_names_no_command`: Checks that `message` names no command-line flag and no `synevyr` command. The app's window shows the same text with no terminal next to it, so a flag there is no help.
- `assert_says_what_to_do_next`: Checks that `error` ends with the step `next`, names no command, as [`assert_names_no_command`] checks, and has no source. The CLI prints each source after the message, so the message holds the system's reason itself, or the reason would follow the step.

## `crates/testkit/src/plays.rs`

- `model_play`: A Play of model work called `name`, told `instructions`.
- `wait_play`: A Play called `name` that waits for a person's OK.
- `playbook_of`: A save of a new playbook called `name`, told "You work on `name`.", that offers `tools`, such as `web.fetch`, and holds `plays` in order.
- `workflow_of`: A workflow called `name` with a box running each of `playbooks`, given ids from 0 in order and placed at the canvas's corner, and no arrows.
- `run_of`: A run of every Play of `playbook` on `input`, with no turn limit, in the workspace [`WORKSPACE`] that [`crate::make_workspace`] makes.

## Keywords

function index, public functions, search before writing, reuse, generated, xtask index
