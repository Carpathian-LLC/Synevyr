//! The error codes a JSON-RPC error carries.

use serde::{Deserialize, Serialize};

/// A JSON-RPC error code. The negative range is JSON-RPC's own; Synevyr's start at 1000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ErrorCode(pub i32);

impl ErrorCode {
    /// The line is not JSON.
    pub const PARSE_ERROR: Self = Self(-32_700);
    /// The JSON is not a JSON-RPC request.
    pub const INVALID_REQUEST: Self = Self(-32_600);
    /// No such method.
    pub const METHOD_NOT_FOUND: Self = Self(-32_601);
    /// The parameters don't match the method.
    pub const INVALID_PARAMS: Self = Self(-32_602);
    /// The daemon failed in a way the caller can't fix.
    pub const INTERNAL: Self = Self(-32_603);
    /// The client and daemon share no protocol version.
    pub const VERSION_UNSUPPORTED: Self = Self(1_000);
    /// A method was called before `protocol.version`.
    pub const NOT_NEGOTIATED: Self = Self(1_001);
    /// The request was cancelled before it finished.
    pub const CANCELLED: Self = Self(1_002);
    /// No provider is configured, so nothing can answer.
    pub const NO_PROVIDER: Self = Self(1_100);
    /// No configured provider offers the requested model.
    pub const MODEL_NOT_FOUND: Self = Self(1_101);
    /// More than one model could answer and the request named none.
    pub const MODEL_REQUIRED: Self = Self(1_102);
    /// The catalog has no entry with that id.
    pub const UNKNOWN_CATALOG_ENTRY: Self = Self(1_103);
    /// A provider with that name is already configured.
    pub const PROVIDER_EXISTS: Self = Self(1_104);
    /// No provider with that name is configured.
    pub const PROVIDER_NOT_FOUND: Self = Self(1_105);
    /// The provider could not be reached, refused the key, or answered with an error.
    pub const PROVIDER_FAILED: Self = Self(1_106);
    /// The provider needs an API key and none was given.
    pub const KEY_REQUIRED: Self = Self(1_107);
    /// The workspace has no workflow by that name.
    pub const WORKFLOW_NOT_FOUND: Self = Self(1_200);
    /// No run with that number exists.
    pub const RUN_NOT_FOUND: Self = Self(1_201);
    /// The run isn't waiting for an approval.
    pub const RUN_NOT_WAITING: Self = Self(1_202);
    /// The workspace already has a workflow by that name.
    pub const WORKFLOW_EXISTS: Self = Self(1_203);
    /// The run has finished, so there's nothing left to steer.
    pub const RUN_FINISHED: Self = Self(1_204);
    /// The run is still going or waiting for an approval, so it can't be deleted yet.
    pub const RUN_STILL_GOING: Self = Self(1_205);
    /// No tool with that name exists.
    pub const TOOL_NOT_FOUND: Self = Self(1_300);
    /// No tool call with that id is waiting for a decision: it was decided, or it stopped.
    pub const CALL_NOT_WAITING: Self = Self(1_301);
    /// The grade is below the lowest grade the tool can run at.
    pub const GRADE_BELOW_FLOOR: Self = Self(1_302);
    /// The model kept calling tools past the most rounds one answer may take.
    pub const ROUND_LIMIT: Self = Self(1_303);
    /// The model reported a problem it couldn't get past, so its step stopped.
    pub const STEP_BLOCKED: Self = Self(1_304);
    /// No playbook with that name is saved.
    pub const PLAYBOOK_NOT_FOUND: Self = Self(1_400);
    /// Another playbook is already saved under that name.
    pub const PLAYBOOK_EXISTS: Self = Self(1_401);
    /// A workflow uses the playbook, so it can't be deleted.
    pub const PLAYBOOK_IN_USE: Self = Self(1_402);
    /// The playbook offers tools and the model can't call them.
    pub const PLAYBOOK_NEEDS_TOOLS: Self = Self(1_403);
    /// No playbook suggestion has that id: it was kept, discarded, or never made.
    pub const SUGGESTION_NOT_FOUND: Self = Self(1_404);
    /// The playbook changed after the suggestion was made, so keeping it would undo that
    /// change.
    pub const SUGGESTION_STALE: Self = Self(1_405);
    /// Another integration is already connected under that name.
    pub const INTEGRATION_EXISTS: Self = Self(1_500);
    /// No integration with that name is connected.
    pub const INTEGRATION_NOT_FOUND: Self = Self(1_501);
    /// The integration's server couldn't be started or reached, refused, or broke the
    /// protocol.
    pub const INTEGRATION_FAILED: Self = Self(1_502);
    /// A tool the server offers would take a name another tool already has.
    pub const TOOL_NAME_CONFLICT: Self = Self(1_503);
    /// A saved playbook offers one of the integration's tools, so it can't be removed.
    pub const INTEGRATION_IN_USE: Self = Self(1_504);
    /// No skill with that name is saved.
    pub const SKILL_NOT_FOUND: Self = Self(1_600);
    /// Another skill is already saved under that name.
    pub const SKILL_EXISTS: Self = Self(1_601);
    /// A playbook includes the skill, so it can't be deleted.
    pub const SKILL_IN_USE: Self = Self(1_602);
    /// No memory has that id.
    pub const MEMORY_NOT_FOUND: Self = Self(1_700);
    /// No file is at that path in the workspace.
    pub const WORKSPACE_FILE_NOT_FOUND: Self = Self(1_800);
    /// No workspace has that id.
    pub const WORKSPACE_NOT_FOUND: Self = Self(1_801);
    /// Another workspace already has that name.
    pub const WORKSPACE_EXISTS: Self = Self(1_802);
    /// No saved chat has that id.
    pub const CHAT_NOT_FOUND: Self = Self(1_803);
    /// The person isn't signed in to a Carpathian account.
    pub const NOT_SIGNED_IN: Self = Self(1_900);
    /// Signing in to Carpathian didn't finish: the person declined, the time limit passed, or
    /// Carpathian's answer broke the sign-in's rules.
    pub const SIGN_IN_FAILED: Self = Self(1_901);
    /// Carpathian couldn't be reached, and what the daemon last heard is too old to trust.
    pub const CARPATHIAN_UNREACHABLE: Self = Self(1_902);
    // 1_903 meant a playbook needed a level the person didn't hold. Such a playbook is now
    // hidden and answers as not found, so the code is retired and never reused.
    /// No access level has that id.
    pub const LEVEL_NOT_FOUND: Self = Self(1_904);
    /// Carpathian refused the application, with its reason as the message.
    pub const APPLICATION_REFUSED: Self = Self(1_905);
    /// The playbook or skill came from Carpathian, so it can be used but not changed or deleted.
    pub const READ_ONLY: Self = Self(1_906);
    /// Remote connect is off, so there's nothing to pair, unpair or switch.
    pub const CONNECT_OFF: Self = Self(1_907);
    /// No browser is asking to pair with that id, or its pairing ended.
    pub const PAIRING_NOT_FOUND: Self = Self(1_908);
    /// No paired browser has that id.
    pub const PEER_NOT_FOUND: Self = Self(1_909);
    /// The organization has no Carpathian AI plan, so its models can't be added.
    pub const AI_NOT_ACTIVE: Self = Self(1_910);
    /// The person may not create AI keys in their organization, so its models can't be added.
    pub const AI_KEY_NOT_ALLOWED: Self = Self(1_911);

    /// The constant's name, as the method index and SDKs spell it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::PARSE_ERROR => "PARSE_ERROR",
            Self::INVALID_REQUEST => "INVALID_REQUEST",
            Self::METHOD_NOT_FOUND => "METHOD_NOT_FOUND",
            Self::INVALID_PARAMS => "INVALID_PARAMS",
            Self::INTERNAL => "INTERNAL",
            Self::VERSION_UNSUPPORTED => "VERSION_UNSUPPORTED",
            Self::NOT_NEGOTIATED => "NOT_NEGOTIATED",
            Self::CANCELLED => "CANCELLED",
            Self::NO_PROVIDER => "NO_PROVIDER",
            Self::MODEL_NOT_FOUND => "MODEL_NOT_FOUND",
            Self::MODEL_REQUIRED => "MODEL_REQUIRED",
            Self::UNKNOWN_CATALOG_ENTRY => "UNKNOWN_CATALOG_ENTRY",
            Self::PROVIDER_EXISTS => "PROVIDER_EXISTS",
            Self::PROVIDER_NOT_FOUND => "PROVIDER_NOT_FOUND",
            Self::PROVIDER_FAILED => "PROVIDER_FAILED",
            Self::KEY_REQUIRED => "KEY_REQUIRED",
            Self::WORKFLOW_NOT_FOUND => "WORKFLOW_NOT_FOUND",
            Self::RUN_NOT_FOUND => "RUN_NOT_FOUND",
            Self::RUN_NOT_WAITING => "RUN_NOT_WAITING",
            Self::WORKFLOW_EXISTS => "WORKFLOW_EXISTS",
            Self::RUN_FINISHED => "RUN_FINISHED",
            Self::RUN_STILL_GOING => "RUN_STILL_GOING",
            Self::TOOL_NOT_FOUND => "TOOL_NOT_FOUND",
            Self::CALL_NOT_WAITING => "CALL_NOT_WAITING",
            Self::GRADE_BELOW_FLOOR => "GRADE_BELOW_FLOOR",
            Self::ROUND_LIMIT => "ROUND_LIMIT",
            Self::STEP_BLOCKED => "STEP_BLOCKED",
            Self::PLAYBOOK_NOT_FOUND => "PLAYBOOK_NOT_FOUND",
            Self::PLAYBOOK_EXISTS => "PLAYBOOK_EXISTS",
            Self::PLAYBOOK_IN_USE => "PLAYBOOK_IN_USE",
            Self::PLAYBOOK_NEEDS_TOOLS => "PLAYBOOK_NEEDS_TOOLS",
            Self::SUGGESTION_NOT_FOUND => "SUGGESTION_NOT_FOUND",
            Self::SUGGESTION_STALE => "SUGGESTION_STALE",
            Self::INTEGRATION_EXISTS => "INTEGRATION_EXISTS",
            Self::INTEGRATION_NOT_FOUND => "INTEGRATION_NOT_FOUND",
            Self::INTEGRATION_FAILED => "INTEGRATION_FAILED",
            Self::TOOL_NAME_CONFLICT => "TOOL_NAME_CONFLICT",
            Self::INTEGRATION_IN_USE => "INTEGRATION_IN_USE",
            Self::SKILL_NOT_FOUND => "SKILL_NOT_FOUND",
            Self::SKILL_EXISTS => "SKILL_EXISTS",
            Self::SKILL_IN_USE => "SKILL_IN_USE",
            Self::MEMORY_NOT_FOUND => "MEMORY_NOT_FOUND",
            Self::WORKSPACE_FILE_NOT_FOUND => "WORKSPACE_FILE_NOT_FOUND",
            Self::WORKSPACE_NOT_FOUND => "WORKSPACE_NOT_FOUND",
            Self::WORKSPACE_EXISTS => "WORKSPACE_EXISTS",
            Self::CHAT_NOT_FOUND => "CHAT_NOT_FOUND",
            Self::NOT_SIGNED_IN => "NOT_SIGNED_IN",
            Self::SIGN_IN_FAILED => "SIGN_IN_FAILED",
            Self::CARPATHIAN_UNREACHABLE => "CARPATHIAN_UNREACHABLE",
            Self::LEVEL_NOT_FOUND => "LEVEL_NOT_FOUND",
            Self::APPLICATION_REFUSED => "APPLICATION_REFUSED",
            Self::READ_ONLY => "READ_ONLY",
            Self::CONNECT_OFF => "CONNECT_OFF",
            Self::PAIRING_NOT_FOUND => "PAIRING_NOT_FOUND",
            Self::PEER_NOT_FOUND => "PEER_NOT_FOUND",
            Self::AI_NOT_ACTIVE => "AI_NOT_ACTIVE",
            Self::AI_KEY_NOT_ALLOWED => "AI_KEY_NOT_ALLOWED",
            Self(_) => "UNKNOWN",
        }
    }
}
