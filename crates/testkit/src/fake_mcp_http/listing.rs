//! The tools a modern fake lists: `region` and `broken`, or the ones a test offers instead.

use std::sync::PoisonError;

use serde_json::{Value, json};

use super::{FakeMcpHttp, State};

impl FakeMcpHttp {
    /// From now on, a modern fake lists `tools`, each one as `tools/list` gives it, in place of
    /// `region` and `broken`.
    pub fn offer_tools(&self, tools: Value) {
        *self.state.offered.lock().unwrap_or_else(PoisonError::into_inner) = Some(tools);
    }
}

/// The result a modern fake's `tools/list` answers with.
pub(super) fn listing(state: &State) -> Value {
    let offered = state.offered.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let tools = offered.unwrap_or_else(|| {
        let region = json!({ "type": "string", "x-mcp-header": "Region" });
        let amount = json!({ "type": "number", "x-mcp-header": "Amount" });
        json!([
            { "name": "region", "inputSchema": { "type": "object", "properties": { "region": region } } },
            { "name": "broken", "inputSchema": { "type": "object", "properties": { "amount": amount } } },
        ])
    });
    json!({ "tools": tools })
}
