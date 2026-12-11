//! Carpathian remote connect (protocol 2.1). A person turns it on under Integrations, on the
//! Apps tab, which signs in to Carpathian a second time for one organization. Then a browser
//! they pair with a 6-digit code reaches this computer through Carpathian's relay, with every
//! call sealed end to end, and Carpathian's models can join the model list. The daemon holds
//! the connection, the keys and the paired list. No method here ever carries a token or a key.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Whether remote connect is on, and what it holds.
pub const CONNECT_STATUS: &str = "connect.status";
/// Turns remote connect on through a Carpathian sign-in in the system browser.
pub const CONNECT_TURN_ON: &str = "connect.turn_on";
/// Turns remote connect off and forgets everything it held.
pub const CONNECT_TURN_OFF: &str = "connect.turn_off";
/// Pairs with a browser whose code the person checked, or declines it.
pub const CONNECT_PAIR_DECIDE: &str = "connect.pair_decide";
/// Forgets a paired browser.
pub const CONNECT_UNPAIR: &str = "connect.unpair";
/// Turns Carpathian's models in the model list on or off.
pub const CONNECT_MODELS: &str = "connect.models";

/// The methods a paired browser may call through the relay. The daemon refuses every other
/// one, whatever the browser or Carpathian sends.
pub const REMOTE_METHODS: [&str; 11] = [
    "run.list",
    "run.get",
    "run.watch",
    "playbook.list",
    "model.list",
    "workspace.list",
    "session.complete",
    "playbook.run",
    "run.cancel",
    "run.approve",
    "tool.decide",
];

/// The prefix of the client name a call from a paired browser runs under, followed by the
/// browser's name, so a run it starts shows who started it.
pub const REMOTE_CLIENT: &str = "remote/";

/// A browser paired with this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerInfo {
    /// Carpathian's id for the browser.
    pub id: String,
    /// The name the browser gave, such as `Firefox on Ada's laptop`.
    pub name: String,
    /// When the person paired it, in seconds since the Unix epoch.
    pub paired_at: u64,
}

/// A browser asking to pair, waiting on the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingInfo {
    /// The pairing's id, which `connect.pair_decide` names.
    pub pairing_id: String,
    /// The name the browser gave.
    pub name: String,
    /// The 6-digit code both screens show, once both sides have sent their part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Result of every `connect.*` method: where remote connect stands now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate fact the Apps tab shows, in the shape the wire carries"
)]
pub struct ConnectResult {
    /// Whether remote connect is on.
    pub on: bool,
    /// The organization this computer joined, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Whether the daemon is connected to Carpathian's relay now.
    pub online: bool,
    /// Whether the computer was removed from the organization in Carpathian, which turned
    /// remote connect off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
    /// Whether Carpathian's models are in the model list.
    pub models: bool,
    /// The paired browsers, oldest first.
    #[serde(default)]
    pub peers: Vec<PeerInfo>,
    /// The browsers asking to pair now.
    #[serde(default)]
    pub pairings: Vec<PairingInfo>,
}

/// Parameters of `connect.pair_decide`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairDecideParams {
    /// The pairing the person decided.
    pub pairing_id: String,
    /// `true` pairs, after the person saw the same code on both screens; `false` declines.
    pub accept: bool,
}

/// Parameters of `connect.unpair`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnpairParams {
    /// The paired browser's id.
    pub peer: String,
}

/// Parameters of `connect.models`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectModelsParams {
    /// `true` adds Carpathian's models to the model list; `false` takes them out.
    pub on: bool,
}

pub(super) const STATUS: MethodSpec = MethodSpec {
    name: CONNECT_STATUS,
    direction: Direction::Request,
    summary: "Whether remote connect is on, the organization, whether the relay is connected, \
              the paired browsers and the pairings waiting on the person.",
    params: "none",
    result: "ConnectResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const TURN_ON: MethodSpec = MethodSpec {
    name: CONNECT_TURN_ON,
    direction: Direction::Request,
    summary: "Signs in to Carpathian with scope synevyr.connect, makes this computer's keys, \
              registers it with the organization the person picked and connects to the relay. \
              Sends `account.progress` with the address to open.",
    params: "none",
    result: "ConnectResult",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::SIGN_IN_FAILED,
        ErrorCode::CARPATHIAN_UNREACHABLE,
        ErrorCode::CANCELLED,
    ],
};

pub(super) const TURN_OFF: MethodSpec = MethodSpec {
    name: CONNECT_TURN_OFF,
    direction: Direction::Request,
    summary: "Removes this computer and its AI key in Carpathian as a best effort, revokes the \
              sign-in, then deletes the keys, the paired list and Carpathian's models here \
              whatever Carpathian answered.",
    params: "none",
    result: "ConnectResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const PAIR_DECIDE: MethodSpec = MethodSpec {
    name: CONNECT_PAIR_DECIDE,
    direction: Direction::Request,
    summary: "Pairs with a browser once the person saw the same code on both screens, or \
              declines it. Either way the browser hears the signed decision.",
    params: "PairDecideParams",
    result: "ConnectResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CONNECT_OFF, ErrorCode::PAIRING_NOT_FOUND],
};

pub(super) const UNPAIR: MethodSpec = MethodSpec {
    name: CONNECT_UNPAIR,
    direction: Direction::Request,
    summary: "Forgets a paired browser, so the daemon drops its calls from now on.",
    params: "UnpairParams",
    result: "ConnectResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CONNECT_OFF, ErrorCode::PEER_NOT_FOUND],
};

pub(super) const MODELS: MethodSpec = MethodSpec {
    name: CONNECT_MODELS,
    direction: Direction::Request,
    summary: "Asks Carpathian for an AI key and adds its models to the model list as the \
              provider `carpathian-connect`, or revokes the key and takes them out.",
    params: "ConnectModelsParams",
    result: "ConnectResult",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::CONNECT_OFF,
        ErrorCode::AI_NOT_ACTIVE,
        ErrorCode::AI_KEY_NOT_ALLOWED,
        ErrorCode::PROVIDER_EXISTS,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};
