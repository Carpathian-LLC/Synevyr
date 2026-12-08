//! The tools models can call: listing them, grading them, and deciding a call that waits.

use serde_json::json;
use synevyr_protocol::methods::{
    self, DecideCallParams, Grade, GradeToolParams, ToolCallInfo, ToolInfo, ToolsResult,
};

use super::Client;
use crate::ClientError;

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
        let params = DecideCallParams { call: call.to_owned(), approve };
        self.call(methods::TOOL_DECIDE, &params).await
    }
}
