use synevyr_protocol::Message;

use super::messages;

fn methods(text: &str) -> Vec<String> {
    messages(text)
        .into_iter()
        .map(|message| match message {
            Ok(Message::Request(request)) => request.method,
            Ok(Message::Notification(note)) => note.method,
            Ok(Message::Response(_)) => "response".to_owned(),
            Err(_) => "error".to_owned(),
        })
        .collect()
}

#[test]
fn messages_single_message_is_read_as_one() {
    assert_eq!(methods(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), ["response"]);
}

#[test]
fn messages_batch_yields_each_element_in_order() {
    let batch = r#" [{"jsonrpc":"2.0","id":"p","method":"ping"},
        {"jsonrpc":"2.0","method":"notifications/progress"},
        {"jsonrpc":"2.0","id":1,"result":{}}]"#;

    assert_eq!(methods(batch), ["ping", "notifications/progress", "response"]);
}

#[test]
fn messages_batch_element_that_isnt_a_message_is_its_own_error() {
    let batch = r#"[{"id":1}, 7, {"jsonrpc":"2.0","id":1,"result":{}}]"#;

    assert_eq!(methods(batch), ["error", "error", "response"]);
}

#[test]
fn messages_broken_array_or_text_is_one_error() {
    assert_eq!(methods(r#"[{"jsonrpc":"2.0","#), ["error"]);
    assert_eq!(methods("running 1 test"), ["error"]);
}
