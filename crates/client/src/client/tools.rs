//! The tools models can call: listing them, grading them, setting them to Auto, and deciding
//! a call that waits.

use serde_json::json;
use synevyr_protocol::methods::{
    self, AutoToolParams, DecideCallParams, Grade, GradeToolParams, ToolCallInfo, ToolInfo,
    ToolsResult,
};

use super::Client;
use crate::ClientError;

#[cfg(test)]
mod tests;

impl Client {
    /// Every tool models can call, with its grade.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn tools(&mut self) -> Result<ToolsResult, ClientError> {
        self.call(methods::TOOL_LIST, &json!({})).await
    }

    /// Sets the grade of `tool`, which decides whether its calls wait for a person.
    ///
    /// # Errors
    ///
    /// Fails with `TOOL_NOT_FOUND` when no tool has that name, or `GRADE_BELOW_FLOOR` when
    /// `grade` is lower than the tool allows.
    pub async fn grade_tool(&mut self, tool: &str, grade: Grade) -> Result<ToolInfo, ClientError> {
        let params = GradeToolParams { tool: tool.to_owned(), grade };
        self.call(methods::TOOL_GRADE, &params).await
    }

    /// Sets `tool` to Auto, so its calls run without asking at any grade, or with `false`
    /// takes it off. The daemon takes it only from a client named as the app or the command
    /// line, in [`methods::PERSON_CLIENTS`].
    ///
    /// # Errors
    ///
    /// Fails with `TOOL_NOT_FOUND` when no tool has that name, or `INVALID_PARAMS` at `/auto`
    /// when this client isn't one a person drives.
    pub async fn auto_tool(&mut self, tool: &str, auto: bool) -> Result<ToolInfo, ClientError> {
        let params = AutoToolParams { tool: tool.to_owned(), auto };
        self.call(methods::TOOL_AUTO, &params).await
    }

    /// Decides the tool call `call`, which is waiting for a person: `true` runs it and `false`
    /// declines it. Answers once the call has started or been declined.
    ///
    /// # Errors
    ///
    /// Fails with `CALL_NOT_WAITING` when no call with that id waits for a decision.
    pub async fn decide_call(
        &mut self,
        call: &str,
        approve: bool,
    ) -> Result<ToolCallInfo, ClientError> {
        self.decide_call_with(&DecideCallParams { call: call.to_owned(), approve, standing: false })
            .await
    }

    /// Decides the waiting tool call `params.call` as `params` asks. With `params.standing`,
    /// the call runs and the later G2 calls of the same tool in its chat answer or run go
    /// without asking. Answers once the call has started or been declined.
    ///
    /// # Errors
    ///
    /// Fails with `CALL_NOT_WAITING` when no call with that id waits for a decision, or with
    /// `INVALID_PARAMS` at `/standing` when a standing approval can't apply: a decline or a
    /// G3 call.
    pub async fn decide_call_with(
        &mut self,
        params: &DecideCallParams,
    ) -> Result<ToolCallInfo, ClientError> {
        self.call(methods::TOOL_DECIDE, params).await
    }
}
