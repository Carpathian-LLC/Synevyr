//! Carpathian accounts and access levels. A person signs in to their Carpathian account from
//! the app, sees the levels Carpathian offers, and applies for one. Carpathian decides who
//! holds which level; the daemon refuses to run a playbook in a category a level gates for a
//! person who doesn't hold it. No method here ever carries a token.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::{ErrorCode, RequestId};

/// Who's signed in to Carpathian, if anyone.
pub const ACCOUNT_STATUS: &str = "account.status";
/// Signs in to a Carpathian account through the system browser.
pub const ACCOUNT_SIGN_IN: &str = "account.sign_in";
/// Notification: the address an `account.sign_in` waits for the person to open.
pub const ACCOUNT_PROGRESS: &str = "account.progress";
/// Signs out of Carpathian and forgets the sign-in.
pub const ACCOUNT_SIGN_OUT: &str = "account.sign_out";
/// Lists the access levels in rank order with the person's status in each.
pub const ACCESS_LIST: &str = "access.list";
/// Applies for an access level.
pub const ACCESS_APPLY: &str = "access.apply";

/// Carpathian's acceptable-use policy, which an application accepts.
pub const ACCEPTABLE_USE_POLICY: &str = "https://carpathian.ai/legal/aup";
/// Where a person without a Carpathian account makes one, telling Carpathian they came from
/// Synevyr.
pub const CARPATHIAN_SIGN_UP: &str = "https://carpathian.ai/signup?service=synevyr";
/// The most characters an application's organization or role holds, after trimming.
pub const MAX_APPLICATION_NAME_CHARS: usize = 200;
/// The most characters an application's intended use or scope holds, after trimming.
pub const MAX_APPLICATION_TEXT_CHARS: usize = 4_000;

/// The Carpathian account a person is signed in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    /// The account's name, such as `Ada Lovelace`.
    pub name: String,
    /// The account's email address.
    pub email: String,
}

/// Result of `account.status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountResult {
    /// Whether a sign-in is kept on this machine.
    pub signed_in: bool,
    /// The account, or `None` when signed out or when Carpathian couldn't be reached to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<AccountInfo>,
}

/// Params of the `account.progress` notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInProgressParams {
    /// The `account.sign_in` request this belongs to.
    pub request: RequestId,
    /// Carpathian's sign-in page for this sign-in, to open in the system browser.
    pub url: String,
}

/// Where a person stands with one access level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelStatus {
    /// Held without an application of its own: an open level, or one below a level held.
    Included,
    /// Never applied for.
    NotRequested,
    /// Applied for and waiting on Carpathian.
    Pending,
    /// Approved by Carpathian.
    Approved,
    /// Denied by Carpathian, with a reason.
    Denied,
    /// Approved once, and the approval has ended. The reason says when (protocol 1.6).
    Ended,
}

/// An access level: a role on Carpathian's ladder, which includes every level below it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelInfo {
    /// The level's id, such as `red-team`.
    pub id: String,
    /// The level's name, such as `Red Team`.
    pub name: String,
    /// What the level is for, in Carpathian's words.
    pub description: String,
    /// Its place on the ladder, from 0. A higher rank includes every lower one.
    pub rank: u32,
    /// Whether everyone holds it without signing in or applying.
    pub open: bool,
    /// The playbook categories it grants, beyond those of the levels below it.
    pub categories: Vec<String>,
    /// Where the person stands with it.
    pub status: LevelStatus,
    /// Carpathian's reason for a denial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Result of `access.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessResult {
    /// Whether a sign-in is kept on this machine.
    pub signed_in: bool,
    /// Whether the statuses come from an earlier check, because Carpathian couldn't be
    /// reached for a new one.
    pub stale: bool,
    /// Every level, lowest rank first.
    pub levels: Vec<LevelInfo>,
    /// When the levels Carpathian last confirmed close, in seconds since the Unix epoch, if it
    /// stays out of reach until then (protocol 2.9). Present only while `stale`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closes_at: Option<u64>,
}

/// Params of `access.apply`: the application, and every field Carpathian is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyParams {
    /// The level applied for, by id.
    pub level: String,
    /// The organization the person tests for.
    pub organization: String,
    /// The person's role there.
    pub role: String,
    /// What they'll use the level for.
    pub intended_use: String,
    /// The targets they're authorized to test.
    pub scope: String,
    /// They confirm they test only systems they own or have written authorization to test.
    #[serde(default)]
    pub authorized_only: bool,
    /// They accept the [`ACCEPTABLE_USE_POLICY`].
    #[serde(default)]
    pub accepts_policy: bool,
}

pub(super) const STATUS: MethodSpec = MethodSpec {
    name: ACCOUNT_STATUS,
    direction: Direction::Request,
    summary: "Who's signed in to Carpathian. Never returns a token.",
    params: "none",
    result: "AccountResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const SIGN_IN: MethodSpec = MethodSpec {
    name: ACCOUNT_SIGN_IN,
    direction: Direction::Request,
    summary: "Signs in to a Carpathian account through the system browser, with OAuth's \
              authorization code grant and PKCE on a loopback redirect. Sends \
              `account.progress` with the address to open.",
    params: "none",
    result: "AccountInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::SIGN_IN_FAILED,
        ErrorCode::CARPATHIAN_UNREACHABLE,
        ErrorCode::CANCELLED,
    ],
};

pub(super) const PROGRESS: MethodSpec = MethodSpec {
    name: ACCOUNT_PROGRESS,
    direction: Direction::ToClient,
    summary: "The address an `account.sign_in` waits for the person to open.",
    params: "SignInProgressParams",
    result: "-",
    errors: &[],
};

pub(super) const SIGN_OUT: MethodSpec = MethodSpec {
    name: ACCOUNT_SIGN_OUT,
    direction: Direction::Request,
    summary: "Revokes the sign-in at Carpathian when it can, then forgets it and every level \
              it held.",
    params: "none",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const LIST: MethodSpec = MethodSpec {
    name: ACCESS_LIST,
    direction: Direction::Request,
    summary: "Lists the access levels, lowest rank first, with what each grants and the \
              person's status in it.",
    params: "none",
    result: "AccessResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const APPLY: MethodSpec = MethodSpec {
    name: ACCESS_APPLY,
    direction: Direction::Request,
    summary: "Sends Carpathian an application for an access level, with exactly the fields \
              given.",
    params: "ApplyParams",
    result: "LevelInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::NOT_SIGNED_IN,
        ErrorCode::LEVEL_NOT_FOUND,
        ErrorCode::APPLICATION_REFUSED,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};
