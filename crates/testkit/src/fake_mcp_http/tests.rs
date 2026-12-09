use crate::wait::tests::run_past_the_limit;
use crate::{FakeMcpHttp, HttpEra};

#[tokio::test(start_paused = true)]
#[should_panic(expected = "the fake MCP server held no tool listing")]
async fn listing_held_when_no_client_lists_tools_fails_instead_of_hanging() {
    let server = FakeMcpHttp::start(HttpEra::Modern).await.unwrap();
    server.hold_tool_listings();
    run_past_the_limit(server.listing_held()).await;
}
