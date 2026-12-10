//! The shape of an entry in the method index.

use crate::ErrorCode;

/// Who sends a message and whether it expects an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// A client calls it and the daemon answers.
    Request,
    /// The daemon sends it to a client while a request runs.
    ToClient,
    /// A client sends it and expects no answer.
    ToDaemon,
}

/// One entry in the method index.
#[derive(Debug, Clone, Copy)]
pub struct MethodSpec {
    /// The method name on the wire.
    pub name: &'static str,
    /// Who sends it.
    pub direction: Direction,
    /// What it does.
    pub summary: &'static str,
    /// The parameter type's name.
    pub params: &'static str,
    /// The result type's name, or `-` for a notification.
    pub result: &'static str,
    /// The errors it can return besides the JSON-RPC ones every method can.
    pub errors: &'static [ErrorCode],
}
