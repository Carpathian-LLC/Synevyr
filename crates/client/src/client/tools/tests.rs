use serde_json::json;
use synevyr_protocol::Response;
use synevyr_protocol::methods::DecideCallParams;

use super::super::tests::connected;

/// The call as the daemon answers once it runs.
fn running() -> serde_json::Value {
    json!({"id": "c-1", "tool": "web.fetch", "grade": "G2", "arguments": {},
        "status": "running", "result": null})
}

#[tokio::test]
async fn decide_call_with_standing_sends_it_and_returns_the_call() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        let params = DecideCallParams { call: "c-1".into(), approve: true, standing: true };
        client.decide_call_with(&params).await
    });
    let request = script.request().await;
    assert_eq!(request.method, "tool.decide");
    assert_eq!(request.params, json!({"call": "c-1", "approve": true, "standing": true}));
    script.write(&Response::ok(request.id, running())).await;
    assert_eq!(call.await.unwrap().unwrap().id, "c-1");
}

#[tokio::test]
async fn decide_call_sends_no_standing() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move { client.decide_call("c-1", true).await });
    let request = script.request().await;
    assert_eq!(request.params, json!({"call": "c-1", "approve": true}));
    script.write(&Response::ok(request.id, running())).await;
    assert_eq!(call.await.unwrap().unwrap().id, "c-1");
}
