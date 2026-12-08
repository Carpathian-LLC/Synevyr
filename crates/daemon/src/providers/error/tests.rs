use synevyr_protocol::methods::Wire;

use super::ProviderError;
use crate::providers::Endpoint;
use crate::secrets::Secret;

fn keyed(key: &str) -> Endpoint {
    Endpoint { wire: Wire::OpenAi, base_url: String::new(), key: Some(Secret::new(key.into())) }
}

#[test]
fn without_key_blanks_every_copy_of_the_key_in_any_error() {
    let echoed = "bad key test-key, test-key";
    let errors = [
        ProviderError::Unreachable(echoed.into()),
        ProviderError::Refused { status: 401, body: echoed.into() },
        ProviderError::Unexpected(echoed.into()),
        ProviderError::NoTools(echoed.into()),
    ];
    for error in errors {
        let shown = error.without_key(&keyed("test-key")).to_string();
        assert!(!shown.contains("test-key") && shown.contains("bad key"), "{shown}");
    }
    let keyless = Endpoint { key: None, ..keyed("test-key") };
    let error = ProviderError::Unexpected(echoed.into());
    assert_eq!(error.clone().without_key(&keyless), error);
}

#[test]
fn without_key_leaves_a_placeholder_key_shorter_than_the_floor_so_words_stay_whole() {
    let body = "registry.ollama.ai/library/gemma:2b does not support tools";
    let error = ProviderError::Refused { status: 400, body: body.into() };
    assert_eq!(error.clone().without_key(&keyed("ollama")), error);
}

#[test]
fn without_key_long_streamed_error_is_cut_to_a_readable_length() {
    let error = ProviderError::Unexpected("x".repeat(1_000));
    let ProviderError::Unexpected(text) = error.without_key(&keyed("test-key")) else {
        panic!("the variant changed");
    };
    assert_eq!(text.chars().count(), 300);
}
