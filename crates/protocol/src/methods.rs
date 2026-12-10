//! Every method and notification the daemon serves, with its parameters and result.
//!
//! [`CATALOG`] lists them for the generated method index, so a method added here and left out
//! of the catalog fails `cargo xtask check`.

#[cfg(test)]
mod tests;

mod accounts;
mod daemon;
mod hooks;
mod integrations;
mod memories;
mod playbooks;
mod providers;
mod sessions;
mod skills;
mod spec;
mod suggestions;
mod tools;
mod workflows;
mod workspaces;

pub use accounts::{
    ACCEPTABLE_USE_POLICY, ACCESS_APPLY, ACCESS_LIST, ACCOUNT_PROGRESS, ACCOUNT_SIGN_IN,
    ACCOUNT_SIGN_OUT, ACCOUNT_STATUS, AccessResult, AccountInfo, AccountResult, ApplyParams,
    LevelInfo, LevelStatus, MAX_APPLICATION_NAME_CHARS, MAX_APPLICATION_TEXT_CHARS, PlaybookGate,
    SignInProgressParams,
};
pub use daemon::{StatusResult, VersionParams, VersionResult};
pub use hooks::{
    HOOK_LIST, HOOK_NOTIFIED, HOOK_REMOVE, HOOK_SAVE, HOOK_WATCH, HookAction, HookEvent, HookInfo,
    HookNotice, HookNotifiedParams, HookParams, HookSpec, HookStart, HooksResult, ListHooksParams,
    MAX_HOOK_DEPTH, SaveHookParams,
};
pub use integrations::{
    AddIntegrationParams, INTEGRATION_ADD, INTEGRATION_LIST, INTEGRATION_PROGRESS,
    INTEGRATION_REFRESH, INTEGRATION_REMOVE, IntegrationInfo, IntegrationKind, IntegrationParams,
    IntegrationProgressParams, IntegrationStage, IntegrationsResult, ServerSpec, VariableNames,
    given_twice, is_variable, not_a_variable, variable_field,
};
pub use memories::{
    KeepMemoryParams, ListMemoriesParams, MAX_MEMORY_CHARS, MEMORY_KEEP, MEMORY_LIST,
    MEMORY_REMOVE, MEMORY_WRITE, MemoriesResult, MemoryInfo, MemoryState, RemoveMemoryParams,
    WriteMemoryParams,
};
pub use playbooks::{
    PlaybookInfo, PlaybookSpec, PlaybooksResult, RemovePlaybookParams, SavePlaybookParams,
};
pub use providers::{
    AddProviderParams, CatalogEntry, CatalogResult, ModelInfo, ModelsResult, ProviderFailure,
    ProviderInfo, ProvidersResult, RemoveProviderParams, Wire,
};
pub use sessions::{CancelParams, ChatMessage, CompleteParams, CompleteResult, DeltaParams, Role};
pub use skills::{
    RemoveSkillParams, SKILL_LIST, SKILL_REMOVE, SKILL_SAVE, SaveSkillParams, SkillInfo, SkillSpec,
    SkillsResult,
};
pub use spec::{Direction, MethodSpec};
pub use suggestions::{
    ListSuggestionsParams, PLAYBOOK_SUGGEST, PlaybookChange, PlaybookText, SUGGESTION_DISCARD,
    SUGGESTION_KEEP, SUGGESTION_LIST, SuggestParams, SuggestionInfo, SuggestionParams,
    SuggestionsResult,
};
pub use tools::{
    AutoToolParams, CallGrant, CallStatus, DecideCallParams, Grade, GradeToolParams,
    PERSON_CLIENTS, ToolCallInfo, ToolCallParams, ToolInfo, ToolsResult, is_person_client,
};
pub use workflows::{
    ApproveRunParams, GOAL_TOOL, GoalCheck, GoalVerdict, ListRunsParams, MAX_TURNS, RUN_STEER,
    RemoveWorkflowParams, RunChangedParams, RunInfo, RunParams, RunStatus, RunStepInfo, RunSummary,
    RunWorkflowParams, RunsResult, SaveWorkflowParams, SteerRunParams, StepKind, StepSpec,
    StepStatus, WorkflowInfo, WorkflowSpec, WorkflowsResult,
};
pub use workspaces::{
    MAX_SHOWN_BYTES, WORKSPACE_CLEAR, WORKSPACE_DELETE, WORKSPACE_FILES, WORKSPACE_LIST,
    WORKSPACE_READ, WorkspaceFile, WorkspaceFileParams, WorkspaceFilesResult, WorkspaceInfo,
    WorkspaceParams, WorkspaceText, WorkspacesResult,
};

use crate::ErrorCode;

/// Agrees on a protocol version. Must be the first call on every connection.
pub const PROTOCOL_VERSION: &str = "protocol.version";
/// Reports the daemon's version, uptime and configured providers.
pub const DAEMON_STATUS: &str = "daemon.status";
/// Lists the AI platforms the daemon knows how to reach.
pub const PROVIDER_CATALOG: &str = "provider.catalog";
/// Connects a provider: probes it, finds its models, and stores its key in the OS keychain.
pub const PROVIDER_ADD: &str = "provider.add";
/// Lists the configured providers.
pub const PROVIDER_LIST: &str = "provider.list";
/// Disconnects a provider and deletes its key.
pub const PROVIDER_REMOVE: &str = "provider.remove";
/// Lists every model the configured providers offer, asking each provider afresh.
pub const MODEL_LIST: &str = "model.list";
/// Routes a conversation to a model and streams the reply back.
pub const SESSION_COMPLETE: &str = "session.complete";
/// Notification: one piece of a streamed reply.
pub const SESSION_DELTA: &str = "session.delta";
/// Notification: a tool call the model made changed, such as one now waiting for a person.
pub const SESSION_TOOL: &str = "session.tool";
/// Notification: stop a request in flight, including the upstream call it made.
pub const CANCEL: &str = "$/cancel";
/// Saves a new or edited workflow, never over another one.
pub const WORKFLOW_SAVE: &str = "workflow.save";
/// Lists every workflow with its most recent run.
pub const WORKFLOW_LIST: &str = "workflow.list";
/// Deletes a workflow. Its past runs are kept.
pub const WORKFLOW_REMOVE: &str = "workflow.remove";
/// Starts a run of a workflow and answers at once with the run's number.
pub const WORKFLOW_RUN: &str = "workflow.run";
/// Lists recent runs and every run still waiting for approval, newest first.
pub const RUN_LIST: &str = "run.list";
/// Reports one run with every step and its output.
pub const RUN_GET: &str = "run.get";
/// Streams a run's changes as `run.changed` until it finishes or waits for approval.
pub const RUN_WATCH: &str = "run.watch";
/// Notification: a watched run changed.
pub const RUN_CHANGED: &str = "run.changed";
/// Approves or rejects the step a run is waiting on.
pub const RUN_APPROVE: &str = "run.approve";
/// Stops a run.
pub const RUN_CANCEL: &str = "run.cancel";
/// Lists every tool models can call, with the grade each runs at.
pub const TOOL_LIST: &str = "tool.list";
/// Changes the grade a tool's calls run at.
pub const TOOL_GRADE: &str = "tool.grade";
/// Approves or declines a tool call waiting for a person.
pub const TOOL_DECIDE: &str = "tool.decide";
/// Sets a tool to Auto, so its calls run without asking, or takes it off.
pub const TOOL_AUTO: &str = "tool.auto";
/// Lists every playbook.
pub const PLAYBOOK_LIST: &str = "playbook.list";
/// Saves a new or edited playbook, never over another one.
pub const PLAYBOOK_SAVE: &str = "playbook.save";
/// Deletes a playbook no saved workflow uses.
pub const PLAYBOOK_REMOVE: &str = "playbook.remove";

/// Every method, in the order the method index lists them.
pub const CATALOG: &[MethodSpec] = &[
    MethodSpec {
        name: PROTOCOL_VERSION,
        direction: Direction::Request,
        summary: "Agrees on a protocol version. Must be the first call on every connection.",
        params: "VersionParams",
        result: "VersionResult",
        errors: &[ErrorCode::VERSION_UNSUPPORTED],
    },
    MethodSpec {
        name: DAEMON_STATUS,
        direction: Direction::Request,
        summary: "Reports the daemon's version, uptime and configured providers.",
        params: "none",
        result: "StatusResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: PROVIDER_CATALOG,
        direction: Direction::Request,
        summary: "Lists the AI platforms the daemon knows how to reach.",
        params: "none",
        result: "CatalogResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: PROVIDER_ADD,
        direction: Direction::Request,
        summary: "Connects a provider: probes it, finds its models, stores its key in the keychain.",
        params: "AddProviderParams",
        result: "ProviderInfo",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::UNKNOWN_CATALOG_ENTRY,
            ErrorCode::PROVIDER_EXISTS,
            ErrorCode::KEY_REQUIRED,
            ErrorCode::PROVIDER_FAILED,
            ErrorCode::CANCELLED,
        ],
    },
    MethodSpec {
        name: PROVIDER_LIST,
        direction: Direction::Request,
        summary: "Lists the configured providers.",
        params: "none",
        result: "ProvidersResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: PROVIDER_REMOVE,
        direction: Direction::Request,
        summary: "Disconnects a provider and deletes its key.",
        params: "RemoveProviderParams",
        result: "none",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PROVIDER_NOT_FOUND],
    },
    MethodSpec {
        name: MODEL_LIST,
        direction: Direction::Request,
        summary: "Lists every model the configured providers offer, asking each afresh.",
        params: "none",
        result: "ModelsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CANCELLED],
    },
    MethodSpec {
        name: SESSION_COMPLETE,
        direction: Direction::Request,
        summary: "Routes a conversation to a model and streams the reply as session.delta.",
        params: "CompleteParams",
        result: "CompleteResult",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::NO_PROVIDER,
            ErrorCode::MODEL_NOT_FOUND,
            ErrorCode::MODEL_REQUIRED,
            ErrorCode::PROVIDER_FAILED,
            ErrorCode::ROUND_LIMIT,
            ErrorCode::PLAYBOOK_NOT_FOUND,
            ErrorCode::PLAYBOOK_NEEDS_TOOLS,
            ErrorCode::CANCELLED,
        ],
    },
    MethodSpec {
        name: SESSION_DELTA,
        direction: Direction::ToClient,
        summary: "One piece of a streamed reply, sent while session.complete runs.",
        params: "DeltaParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: SESSION_TOOL,
        direction: Direction::ToClient,
        summary: "A tool call changed, sent while session.complete runs; waiting means decide it.",
        params: "ToolCallParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: CANCEL,
        direction: Direction::ToDaemon,
        summary: "Stops a request in flight, including its upstream call.",
        params: "CancelParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: WORKFLOW_SAVE,
        direction: Direction::Request,
        summary: "Saves a new or edited workflow, never over another one.",
        params: "SaveWorkflowParams",
        result: "WorkflowInfo",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::WORKFLOW_EXISTS,
            ErrorCode::PLAYBOOK_NOT_FOUND,
        ],
    },
    MethodSpec {
        name: WORKFLOW_LIST,
        direction: Direction::Request,
        summary: "Lists every workflow with its most recent run.",
        params: "none",
        result: "WorkflowsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: WORKFLOW_REMOVE,
        direction: Direction::Request,
        summary: "Deletes a workflow. Its past runs are kept.",
        params: "RemoveWorkflowParams",
        result: "none",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKFLOW_NOT_FOUND],
    },
    MethodSpec {
        name: WORKFLOW_RUN,
        direction: Direction::Request,
        summary: "Starts a run of a workflow and answers at once with the run.",
        params: "RunWorkflowParams",
        result: "RunSummary",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::INVALID_PARAMS,
            ErrorCode::WORKFLOW_NOT_FOUND,
        ],
    },
    MethodSpec {
        name: RUN_LIST,
        direction: Direction::Request,
        summary: "Lists recent runs and every run still waiting for approval, newest first.",
        params: "ListRunsParams",
        result: "RunsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: RUN_GET,
        direction: Direction::Request,
        summary: "Reports one run with every step and its output.",
        params: "RunParams",
        result: "RunInfo",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND],
    },
    MethodSpec {
        name: RUN_WATCH,
        direction: Direction::Request,
        summary: "Streams a run as run.changed until it finishes or waits for approval.",
        params: "RunParams",
        result: "RunInfo",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND, ErrorCode::CANCELLED],
    },
    MethodSpec {
        name: RUN_CHANGED,
        direction: Direction::ToClient,
        summary: "A watched run changed, sent while run.watch runs, and once by run.steer as it \
                  queues the instruction.",
        params: "RunChangedParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: RUN_APPROVE,
        direction: Direction::Request,
        summary: "Approves or rejects the step, or the tool call, a run is waiting on.",
        params: "ApproveRunParams",
        result: "RunSummary",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::INVALID_PARAMS,
            ErrorCode::RUN_NOT_FOUND,
            ErrorCode::RUN_NOT_WAITING,
            ErrorCode::CANCELLED,
        ],
    },
    MethodSpec {
        name: RUN_CANCEL,
        direction: Direction::Request,
        summary: "Stops a run. A finished run is left as it is.",
        params: "RunParams",
        result: "RunSummary",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND, ErrorCode::CANCELLED],
    },
    workflows::STEER,
    tools::LIST,
    tools::GRADE,
    tools::DECIDE,
    tools::AUTO,
    playbooks::LIST,
    playbooks::SAVE,
    playbooks::REMOVE,
    suggestions::SUGGEST,
    suggestions::LIST,
    suggestions::KEEP,
    suggestions::DISCARD,
    hooks::LIST,
    hooks::SAVE,
    hooks::REMOVE,
    hooks::WATCH,
    hooks::NOTIFIED,
    integrations::LIST,
    integrations::ADD,
    integrations::PROGRESS,
    integrations::REFRESH,
    integrations::REMOVE,
    skills::LIST,
    skills::SAVE,
    skills::REMOVE,
    memories::LIST,
    memories::KEEP,
    memories::WRITE,
    memories::REMOVE,
    workspaces::LIST,
    workspaces::FILES,
    workspaces::READ,
    workspaces::DELETE,
    workspaces::CLEAR,
    accounts::STATUS,
    accounts::SIGN_IN,
    accounts::PROGRESS,
    accounts::SIGN_OUT,
    accounts::LIST,
    accounts::APPLY,
];
