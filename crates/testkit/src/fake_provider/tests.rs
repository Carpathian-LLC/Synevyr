use synevyr_protocol::methods::Wire;

use super::{FakeProvider, Reply};
use crate::wait::tests::run_past_the_limit;

/// A fake no client ever calls.
async fn uncalled() -> FakeProvider {
    FakeProvider::start(Wire::OpenAi, &["llama"], Reply::Text(Vec::new())).await.unwrap()
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "no client hung up on the fake provider")]
async fn hung_up_when_no_client_calls_fails_instead_of_hanging() {
    run_past_the_limit(uncalled().await.hung_up()).await;
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "the fake provider held no model listing")]
async fn listing_held_when_no_client_lists_models_fails_instead_of_hanging() {
    let fake = uncalled().await;
    fake.hold_model_listings();
    run_past_the_limit(fake.listing_held()).await;
}
