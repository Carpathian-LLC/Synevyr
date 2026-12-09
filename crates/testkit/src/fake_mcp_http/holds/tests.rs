use crate::wait::tests::run_past_the_limit;
use crate::{FakeMcpHttp, HttpEra};

/// A modern fake holding its tool calls, which no client calls.
async fn uncalled() -> FakeMcpHttp {
    let server = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    server.hold_tool_calls();
    server
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "the fake MCP server held no tool call")]
async fn call_held_when_no_client_calls_a_tool_fails_instead_of_hanging() {
    run_past_the_limit(uncalled().await.call_held()).await;
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "no client hung up on the fake MCP server's held call")]
async fn call_dropped_when_no_call_is_held_fails_instead_of_hanging() {
    run_past_the_limit(uncalled().await.call_dropped()).await;
}
