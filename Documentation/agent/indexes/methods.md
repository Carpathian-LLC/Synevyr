# Method index

Every JSON-RPC method and notification the daemon speaks, with the types that carry it and the tutorial that teaches it. `cargo xtask index` generates this file from `CATALOG` in `crates/protocol/src/methods.rs` and the tutorials' `covers:` lists, so never edit it by hand: `cargo xtask check` fails when it doesn't match.

Every method can also fail with `PARSE_ERROR` (-32700), `INVALID_REQUEST` (-32600), `METHOD_NOT_FOUND` (-32601), `INVALID_PARAMS` (-32602), `INTERNAL` (-32603).

## `protocol.version`

Agrees on a protocol version. Must be the first call on every connection.

- Direction: request, client to daemon, answered with a response
- Params: `VersionParams`
- Result: `VersionResult`
- Errors: `VERSION_UNSUPPORTED` (1000)
- Taught in: [first-answer.md](../../user/tutorials/first-answer.md)

## `daemon.status`

Reports the daemon's version, uptime and configured providers.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `StatusResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `provider.catalog`

Lists the AI platforms the daemon knows how to reach.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `CatalogResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `provider.add`

Connects a provider: probes it, finds its models, stores its key in the keychain.

- Direction: request, client to daemon, answered with a response
- Params: `AddProviderParams`
- Result: `ProviderInfo`
- Errors: `NOT_NEGOTIATED` (1001), `UNKNOWN_CATALOG_ENTRY` (1103), `PROVIDER_EXISTS` (1104), `KEY_REQUIRED` (1107), `PROVIDER_FAILED` (1106), `CANCELLED` (1002)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `provider.list`

Lists the configured providers.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ProvidersResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `provider.remove`

Disconnects a provider and deletes its key.

- Direction: request, client to daemon, answered with a response
- Params: `RemoveProviderParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `PROVIDER_NOT_FOUND` (1105)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `model.list`

Lists every model the configured providers offer, asking each afresh.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ModelsResult`
- Errors: `NOT_NEGOTIATED` (1001), `CANCELLED` (1002)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `session.complete`

Routes a conversation to a model and streams the reply as session.delta.

- Direction: request, client to daemon, answered with a response
- Params: `CompleteParams`
- Result: `CompleteResult`
- Errors: `NOT_NEGOTIATED` (1001), `NO_PROVIDER` (1100), `MODEL_NOT_FOUND` (1101), `MODEL_REQUIRED` (1102), `PROVIDER_FAILED` (1106), `ROUND_LIMIT` (1303), `PLAYBOOK_NOT_FOUND` (1400), `PLAYBOOK_NEEDS_TOOLS` (1403), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `CANCELLED` (1002)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md), [memories.md](../../user/tutorials/memories.md), [playbooks.md](../../user/tutorials/playbooks.md), [workspaces.md](../../user/tutorials/workspaces.md)

## `session.delta`

One piece of a streamed reply, sent while session.complete runs.

- Direction: notification, daemon to client
- Params: `DeltaParams`
- Errors: none
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `session.tool`

A tool call changed, sent while session.complete runs; waiting means decide it.

- Direction: notification, daemon to client
- Params: `ToolCallParams`
- Errors: none
- Taught in: [tools.md](../../user/tutorials/tools.md)

## `$/cancel`

Stops a request in flight, including its upstream call.

- Direction: notification, client to daemon
- Params: `CancelParams`
- Errors: none
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md), [first-answer.md](../../user/tutorials/first-answer.md)

## `run.list`

Lists recent runs and every run still waiting for approval, newest first.

- Direction: request, client to daemon, answered with a response
- Params: `ListRunsParams`
- Result: `RunsResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.get`

Reports one run with every step and its output.

- Direction: request, client to daemon, answered with a response
- Params: `RunParams`
- Result: `RunInfo`
- Errors: `NOT_NEGOTIATED` (1001), `RUN_NOT_FOUND` (1201)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.watch`

Streams a run as run.changed until it finishes or waits for approval.

- Direction: request, client to daemon, answered with a response
- Params: `RunParams`
- Result: `RunInfo`
- Errors: `NOT_NEGOTIATED` (1001), `RUN_NOT_FOUND` (1201), `CANCELLED` (1002)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.changed`

A watched run changed, sent while run.watch runs, and once by run.steer as it queues the instruction.

- Direction: notification, daemon to client
- Params: `RunChangedParams`
- Errors: none
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.approve`

Approves or rejects the step, or the tool call, a run is waiting on.

- Direction: request, client to daemon, answered with a response
- Params: `ApproveRunParams`
- Result: `RunSummary`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `RUN_NOT_FOUND` (1201), `RUN_NOT_WAITING` (1202), `CANCELLED` (1002)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.cancel`

Stops a run. A finished run is left as it is.

- Direction: request, client to daemon, answered with a response
- Params: `RunParams`
- Result: `RunSummary`
- Errors: `NOT_NEGOTIATED` (1001), `RUN_NOT_FOUND` (1201), `CANCELLED` (1002)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.steer`

Sends a running run's model an instruction. Sends run.changed once it's queued, and answers once the model takes it.

- Direction: request, client to daemon, answered with a response
- Params: `SteerRunParams`
- Result: `RunSummary`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `RUN_NOT_FOUND` (1201), `RUN_FINISHED` (1204), `CANCELLED` (1002)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.delete`

Deletes one finished run and everything it recorded. A run still going or waiting for an approval stays.

- Direction: request, client to daemon, answered with a response
- Params: `RunParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `RUN_NOT_FOUND` (1201), `RUN_STILL_GOING` (1205)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `run.clear`

Deletes every finished run in one workspace. Runs still going or waiting for an approval stay.

- Direction: request, client to daemon, answered with a response
- Params: `ClearRunsParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [runs.md](../../user/tutorials/runs.md)

## `tool.list`

Lists every tool models can call, with the grade each runs at.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ToolsResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [integrations.md](../../user/tutorials/integrations.md), [tools.md](../../user/tutorials/tools.md)

## `tool.grade`

Changes the grade a tool's calls run at, never below its floor.

- Direction: request, client to daemon, answered with a response
- Params: `GradeToolParams`
- Result: `ToolInfo`
- Errors: `NOT_NEGOTIATED` (1001), `TOOL_NOT_FOUND` (1300), `GRADE_BELOW_FLOOR` (1302)
- Taught in: [integrations.md](../../user/tutorials/integrations.md), [tools.md](../../user/tutorials/tools.md)

## `tool.decide`

Approves or declines a tool call waiting for a person, then reports it. With standing, the approval also lets the same tool's later G2 calls in that chat answer or run go without asking.

- Direction: request, client to daemon, answered with a response
- Params: `DecideCallParams`
- Result: `ToolCallInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `CALL_NOT_WAITING` (1301), `CANCELLED` (1002)
- Taught in: [tools.md](../../user/tutorials/tools.md)

## `tool.auto`

Sets a tool to Auto, so its calls run without asking at any grade, or takes it off. Only the app and the command line may send it.

- Direction: request, client to daemon, answered with a response
- Params: `AutoToolParams`
- Result: `ToolInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `TOOL_NOT_FOUND` (1300)
- Taught in: [tools.md](../../user/tutorials/tools.md)

## `playbook.list`

Lists every playbook the person may use. One whose access level they don't hold is left out.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `PlaybooksResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `playbook.save`

Saves a new or edited playbook, in a workspace or in the Playbook Library, never over another one the person can see, and never over one from Carpathian.

- Direction: request, client to daemon, answered with a response
- Params: `SavePlaybookParams`
- Result: `PlaybookInfo`
- Errors: `NOT_NEGOTIATED` (1001), `PLAYBOOK_EXISTS` (1401), `PLAYBOOK_NOT_FOUND` (1400), `TOOL_NOT_FOUND` (1300), `SKILL_NOT_FOUND` (1600), `WORKSPACE_NOT_FOUND` (1801), `READ_ONLY` (1906), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md), [skills.md](../../user/tutorials/skills.md)

## `playbook.remove`

Deletes a playbook no workflow uses, with its memories. One from Carpathian can't be deleted.

- Direction: request, client to daemon, answered with a response
- Params: `RemovePlaybookParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `PLAYBOOK_NOT_FOUND` (1400), `PLAYBOOK_IN_USE` (1402), `READ_ONLY` (1906), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `playbook.run`

Starts a run of a playbook's Plays, or of one Play, and answers at once with the run.

- Direction: request, client to daemon, answered with a response
- Params: `RunPlaybookParams`
- Result: `RunSummary`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `PLAYBOOK_NOT_FOUND` (1400), `WORKSPACE_NOT_FOUND` (1801), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `playbook.copy`

Copies a playbook into a workspace or into the Playbook Library under a new name. A workspace copy of a Library playbook can take the Library playbook's later changes.

- Direction: request, client to daemon, answered with a response
- Params: `CopyPlaybookParams`
- Result: `PlaybookInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `PLAYBOOK_NOT_FOUND` (1400), `PLAYBOOK_EXISTS` (1401), `WORKSPACE_NOT_FOUND` (1801), `TOOL_NOT_FOUND` (1300), `SKILL_NOT_FOUND` (1600), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `playbook.update`

Replaces a workspace playbook's content with the Playbook Library playbook it's a copy of, keeping its name and workspace.

- Direction: request, client to daemon, answered with a response
- Params: `UpdatePlaybookParams`
- Result: `PlaybookInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `PLAYBOOK_NOT_FOUND` (1400), `TOOL_NOT_FOUND` (1300), `SKILL_NOT_FOUND` (1600), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `playbook.suggest`

Asks a model to review a playbook, and a finished run that used it, and stores the changes it suggests to the description, instructions, skills or Plays' instructions for a person to keep or discard.

- Direction: request, client to daemon, answered with a response
- Params: `SuggestParams`
- Result: `SuggestionInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `PLAYBOOK_NOT_FOUND` (1400), `RUN_NOT_FOUND` (1201), `NO_PROVIDER` (1100), `MODEL_NOT_FOUND` (1101), `MODEL_REQUIRED` (1102), `PROVIDER_FAILED` (1106), `CANCELLED` (1002)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `suggestion.list`

Lists the playbook suggestions waiting for a person, newest first, for one playbook or every one.

- Direction: request, client to daemon, answered with a response
- Params: `ListSuggestionsParams`
- Result: `SuggestionsResult`
- Errors: `NOT_NEGOTIATED` (1001), `PLAYBOOK_NOT_FOUND` (1400)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `suggestion.keep`

Applies a suggestion to its playbook and removes it, unless the playbook changed since it was made.

- Direction: request, client to daemon, answered with a response
- Params: `SuggestionParams`
- Result: `PlaybookInfo`
- Errors: `NOT_NEGOTIATED` (1001), `SUGGESTION_NOT_FOUND` (1404), `SUGGESTION_STALE` (1405), `SKILL_NOT_FOUND` (1600)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `suggestion.discard`

Discards a suggestion, leaving its playbook as it is.

- Direction: request, client to daemon, answered with a response
- Params: `SuggestionParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `SUGGESTION_NOT_FOUND` (1404)
- Taught in: [playbooks.md](../../user/tutorials/playbooks.md)

## `integration.list`

Lists every integration with its tools. Secrets are never listed.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `IntegrationsResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [integrations.md](../../user/tutorials/integrations.md)

## `integration.add`

Connects an MCP server, lists its tools, and saves it only when both work.

- Direction: request, client to daemon, answered with a response
- Params: `AddIntegrationParams`
- Result: `IntegrationInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INTEGRATION_EXISTS` (1500), `INTEGRATION_FAILED` (1502), `TOOL_NAME_CONFLICT` (1503), `CANCELLED` (1002)
- Taught in: [integrations.md](../../user/tutorials/integrations.md)

## `integration.progress`

How far an `integration.add` or `integration.refresh` has got.

- Direction: notification, daemon to client
- Params: `IntegrationProgressParams`
- Errors: none
- Taught in: [integrations.md](../../user/tutorials/integrations.md)

## `integration.refresh`

Connects to an integration afresh and takes the tools it offers now. A failure keeps the tools it had, and an integration removed before the refresh finishes gets none of them back.

- Direction: request, client to daemon, answered with a response
- Params: `IntegrationParams`
- Result: `IntegrationInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INTEGRATION_NOT_FOUND` (1501), `INTEGRATION_FAILED` (1502), `TOOL_NAME_CONFLICT` (1503), `CANCELLED` (1002)
- Taught in: [integrations.md](../../user/tutorials/integrations.md)

## `integration.remove`

Disconnects an integration no saved playbook offers a tool of, and deletes its tools, their grades and its secrets.

- Direction: request, client to daemon, answered with a response
- Params: `IntegrationParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `INTEGRATION_NOT_FOUND` (1501), `INTEGRATION_IN_USE` (1504)
- Taught in: [integrations.md](../../user/tutorials/integrations.md)

## `skill.list`

Lists every skill the person may use. One whose access level they don't hold is left out.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `SkillsResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [skills.md](../../user/tutorials/skills.md)

## `skill.save`

Saves a new or edited skill, never over another one. A rename moves every playbook that includes it.

- Direction: request, client to daemon, answered with a response
- Params: `SaveSkillParams`
- Result: `SkillInfo`
- Errors: `NOT_NEGOTIATED` (1001), `SKILL_EXISTS` (1601), `SKILL_NOT_FOUND` (1600), `READ_ONLY` (1906), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [skills.md](../../user/tutorials/skills.md)

## `skill.remove`

Deletes a skill, taking it out of every playbook that includes it.

- Direction: request, client to daemon, answered with a response
- Params: `RemoveSkillParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `SKILL_NOT_FOUND` (1600), `READ_ONLY` (1906), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [skills.md](../../user/tutorials/skills.md)

## `skill.switch`

Turns a skill off in one workspace, or back on. A model working in the workspace neither sees an off skill listed nor reads it. `workspace.list` names the skills each workspace has off.

- Direction: request, client to daemon, answered with a response
- Params: `SwitchSkillParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `SKILL_NOT_FOUND` (1600), `WORKSPACE_NOT_FOUND` (1801), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [skills.md](../../user/tutorials/skills.md)

## `memory.list`

Lists memories, newest first: one workspace's workspace memories, the platform memories, or both, suggested, kept or either.

- Direction: request, client to daemon, answered with a response
- Params: `ListMemoriesParams`
- Result: `MemoriesResult`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [memories.md](../../user/tutorials/memories.md)

## `memory.keep`

Keeps a suggested memory, or edits a kept one's text, so models where it applies read it.

- Direction: request, client to daemon, answered with a response
- Params: `KeepMemoryParams`
- Result: `MemoryInfo`
- Errors: `NOT_NEGOTIATED` (1001), `MEMORY_NOT_FOUND` (1700)
- Taught in: [memories.md](../../user/tutorials/memories.md)

## `memory.write`

Writes a kept memory: a workspace memory, or a platform memory.

- Direction: request, client to daemon, answered with a response
- Params: `WriteMemoryParams`
- Result: `MemoryInfo`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [memories.md](../../user/tutorials/memories.md)

## `memory.promote`

Makes a workspace memory a platform memory, so every answer reads it once kept.

- Direction: request, client to daemon, answered with a response
- Params: `PromoteMemoryParams`
- Result: `MemoryInfo`
- Errors: `NOT_NEGOTIATED` (1001), `MEMORY_NOT_FOUND` (1700)
- Taught in: [memories.md](../../user/tutorials/memories.md)

## `memory.remove`

Discards a suggested memory or forgets a kept one.

- Direction: request, client to daemon, answered with a response
- Params: `RemoveMemoryParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `MEMORY_NOT_FOUND` (1700)
- Taught in: [memories.md](../../user/tutorials/memories.md)

## `workspace.create`

Makes a workspace and its folder, with a README.md holding its name and description and empty files and notes folders.

- Direction: request, client to daemon, answered with a response
- Params: `CreateWorkspaceParams`
- Result: `WorkspaceInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_EXISTS` (1802)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.list`

Lists every workspace by name, with its folder and how much it holds.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `WorkspacesResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.rename`

Gives a workspace a new name, and its README.md the new heading.

- Direction: request, client to daemon, answered with a response
- Params: `RenameWorkspaceParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `WORKSPACE_EXISTS` (1802)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.remove`

Removes a workspace and deletes its folder with every file in it.

- Direction: request, client to daemon, answered with a response
- Params: `WorkspaceParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.files`

Lists the files in a workspace, with each one's size and when it changed, and its folders, empty ones too.

- Direction: request, client to daemon, answered with a response
- Params: `WorkspaceParams`
- Result: `WorkspaceFilesResult`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.read`

Reads a file in a workspace, its text cut short past 256 KiB.

- Direction: request, client to daemon, answered with a response
- Params: `WorkspaceFileParams`
- Result: `WorkspaceText`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `WORKSPACE_FILE_NOT_FOUND` (1800)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.save`

Saves text to a file in a workspace, making the file and the folders above it when they aren't there yet.

- Direction: request, client to daemon, answered with a response
- Params: `SaveWorkspaceFileParams`
- Result: `WorkspacePath`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.make`

Makes an empty file or folder in a workspace, refusing a path already in use.

- Direction: request, client to daemon, answered with a response
- Params: `MakeWorkspacePathParams`
- Result: `WorkspacePath`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.move`

Moves or renames a file or folder in a workspace, refusing a path already in use.

- Direction: request, client to daemon, answered with a response
- Params: `MoveWorkspacePathParams`
- Result: `WorkspacePath`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `WORKSPACE_FILE_NOT_FOUND` (1800)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.delete`

Deletes a file, or a folder with everything in it, from a workspace.

- Direction: request, client to daemon, answered with a response
- Params: `WorkspaceFileParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `WORKSPACE_FILE_NOT_FOUND` (1800)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `workspace.clear`

Deletes every file and folder in a workspace.

- Direction: request, client to daemon, answered with a response
- Params: `WorkspaceParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [workspaces.md](../../user/tutorials/workspaces.md)

## `chat.list`

Lists one workspace's saved chats, newest first.

- Direction: request, client to daemon, answered with a response
- Params: `ListChatsParams`
- Result: `ChatsResult`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md)

## `chat.get`

Opens one saved chat with every message in it.

- Direction: request, client to daemon, answered with a response
- Params: `ChatParams`
- Result: `SavedChat`
- Errors: `NOT_NEGOTIATED` (1001), `CHAT_NOT_FOUND` (1803)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md)

## `chat.delete`

Deletes one saved chat.

- Direction: request, client to daemon, answered with a response
- Params: `ChatParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `CHAT_NOT_FOUND` (1803)
- Taught in: [desktop-app.md](../../user/tutorials/desktop-app.md)

## `workflow.list`

Lists a workspace's workflows, by name.

- Direction: request, client to daemon, answered with a response
- Params: `ListWorkflowsParams`
- Result: `WorkflowsResult`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801)
- Taught in: [workflows.md](../../user/tutorials/workflows.md)

## `workflow.get`

Reports one workflow of a workspace, with its boxes and arrows.

- Direction: request, client to daemon, answered with a response
- Params: `WorkflowParams`
- Result: `WorkflowInfo`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801), `WORKFLOW_NOT_FOUND` (1200)
- Taught in: [workflows.md](../../user/tutorials/workflows.md)

## `workflow.save`

Saves a new or edited workflow in a workspace, never over another one.

- Direction: request, client to daemon, answered with a response
- Params: `SaveWorkflowParams`
- Result: `WorkflowInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `WORKFLOW_EXISTS` (1203), `WORKFLOW_NOT_FOUND` (1200), `PLAYBOOK_NOT_FOUND` (1400), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [workflows.md](../../user/tutorials/workflows.md)

## `workflow.remove`

Deletes a workflow from a workspace. Its runs stay in the history.

- Direction: request, client to daemon, answered with a response
- Params: `WorkflowParams`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001), `WORKSPACE_NOT_FOUND` (1801), `WORKFLOW_NOT_FOUND` (1200)
- Taught in: [workflows.md](../../user/tutorials/workflows.md)

## `workflow.run`

Starts a run of a workflow, which follows its arrows from box to box, and answers at once with the run.

- Direction: request, client to daemon, answered with a response
- Params: `RunWorkflowParams`
- Result: `RunSummary`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `WORKSPACE_NOT_FOUND` (1801), `WORKFLOW_NOT_FOUND` (1200)
- Taught in: [workflows.md](../../user/tutorials/workflows.md)

## `account.status`

Who's signed in to Carpathian. Never returns a token.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `AccountResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `account.sign_in`

Signs in to a Carpathian account through the system browser, with OAuth's authorization code grant and PKCE on a loopback redirect. Sends `account.progress` with the address to open.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `AccountInfo`
- Errors: `NOT_NEGOTIATED` (1001), `SIGN_IN_FAILED` (1901), `CARPATHIAN_UNREACHABLE` (1902), `CANCELLED` (1002)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `account.progress`

The address an `account.sign_in` waits for the person to open.

- Direction: notification, daemon to client
- Params: `SignInProgressParams`
- Errors: none
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `account.sign_out`

Revokes the sign-in at Carpathian when it can, then forgets it and every level it held.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `none`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `access.list`

Lists the access levels, lowest rank first, with what each grants and the person's status in it.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `AccessResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `access.apply`

Sends Carpathian an application for an access level, with exactly the fields given.

- Direction: request, client to daemon, answered with a response
- Params: `ApplyParams`
- Result: `LevelInfo`
- Errors: `NOT_NEGOTIATED` (1001), `INVALID_PARAMS` (-32602), `NOT_SIGNED_IN` (1900), `LEVEL_NOT_FOUND` (1904), `APPLICATION_REFUSED` (1905), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `content.status`

Where the download of Carpathian's playbooks and skills stands, with the counts and time of the last one that finished.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ContentStatus`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `content.refresh`

Starts a download of Carpathian's playbooks and skills and answers at once with the status. One already running is answered, never doubled.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ContentStatus`
- Errors: `NOT_NEGOTIATED` (1001), `NOT_SIGNED_IN` (1900)
- Taught in: [carpathian-account.md](../../user/tutorials/carpathian-account.md)

## `connect.status`

Whether remote connect is on, the organization, whether the relay is connected, the paired browsers and the pairings waiting on the person.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ConnectResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [remote-connect.md](../../user/tutorials/remote-connect.md)

## `connect.turn_on`

Signs in to Carpathian with scope synevyr.connect, makes this computer's keys, registers it with the organization the person picked and connects to the relay. Sends `account.progress` with the address to open.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ConnectResult`
- Errors: `NOT_NEGOTIATED` (1001), `SIGN_IN_FAILED` (1901), `CARPATHIAN_UNREACHABLE` (1902), `CANCELLED` (1002)
- Taught in: [remote-connect.md](../../user/tutorials/remote-connect.md)

## `connect.turn_off`

Removes this computer and its AI key in Carpathian as a best effort, revokes the sign-in, then deletes the keys, the paired list and Carpathian's models here whatever Carpathian answered.

- Direction: request, client to daemon, answered with a response
- Params: `none`
- Result: `ConnectResult`
- Errors: `NOT_NEGOTIATED` (1001)
- Taught in: [remote-connect.md](../../user/tutorials/remote-connect.md)

## `connect.pair_decide`

Pairs with a browser once the person saw the same code on both screens, or declines it. Either way the browser hears the signed decision.

- Direction: request, client to daemon, answered with a response
- Params: `PairDecideParams`
- Result: `ConnectResult`
- Errors: `NOT_NEGOTIATED` (1001), `CONNECT_OFF` (1907), `PAIRING_NOT_FOUND` (1908)
- Taught in: [remote-connect.md](../../user/tutorials/remote-connect.md)

## `connect.unpair`

Forgets a paired browser, so the daemon drops its calls from now on.

- Direction: request, client to daemon, answered with a response
- Params: `UnpairParams`
- Result: `ConnectResult`
- Errors: `NOT_NEGOTIATED` (1001), `CONNECT_OFF` (1907), `PEER_NOT_FOUND` (1909)
- Taught in: [remote-connect.md](../../user/tutorials/remote-connect.md)

## `connect.models`

Asks Carpathian for an AI key and adds its models to the model list as the provider `carpathian-connect`, or revokes the key and takes them out.

- Direction: request, client to daemon, answered with a response
- Params: `ConnectModelsParams`
- Result: `ConnectResult`
- Errors: `NOT_NEGOTIATED` (1001), `CONNECT_OFF` (1907), `AI_NOT_ACTIVE` (1910), `AI_KEY_NOT_ALLOWED` (1911), `PROVIDER_EXISTS` (1104), `CARPATHIAN_UNREACHABLE` (1902)
- Taught in: [remote-connect.md](../../user/tutorials/remote-connect.md)

## Keywords

method index, protocol methods, JSON-RPC, notifications, error codes, params, results, tutorials, covers, generated, xtask index
