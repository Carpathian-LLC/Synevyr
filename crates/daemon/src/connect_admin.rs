//! The `connect.*` methods: remote connect as the person's own clients see and change it.
//! A paired browser can't call any of them.

use serde_json::Value;
use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{
    self, ConnectModelsParams, ConnectResult, PairDecideParams, UnpairParams,
};

use crate::connect;
use crate::context::{Call, result};

/// Where remote connect stands.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn status(call: &Call) -> Result<Value, RpcError> {
    answer(methods::CONNECT_STATUS, connect::status(&call.shared).await)
}

/// Turns remote connect on, sending `account.progress` with the sign-in address.
///
/// # Errors
///
/// Fails as [`connect::turn_on`] does.
pub async fn turn_on(call: &Call) -> Result<Value, RpcError> {
    answer(methods::CONNECT_TURN_ON, connect::turn_on(call).await)
}

/// Turns remote connect off and forgets everything it kept.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn turn_off(call: &Call) -> Result<Value, RpcError> {
    answer(methods::CONNECT_TURN_OFF, connect::turn_off(&call.shared, false).await)
}

/// Pairs with a browser, or declines it, once the person checked the code.
///
/// # Errors
///
/// Fails as [`connect::decide`] does.
pub async fn pair_decide(call: &Call, params: PairDecideParams) -> Result<Value, RpcError> {
    answer(methods::CONNECT_PAIR_DECIDE, connect::decide(&call.shared, params).await)
}

/// Forgets a paired browser.
///
/// # Errors
///
/// Fails as [`connect::unpair`] does.
pub async fn unpair(call: &Call, params: UnpairParams) -> Result<Value, RpcError> {
    answer(methods::CONNECT_UNPAIR, connect::unpair(&call.shared, params.peer).await)
}

/// Turns Carpathian's models on or off.
///
/// # Errors
///
/// Fails as [`connect::set_models`] does.
pub async fn models(call: &Call, params: ConnectModelsParams) -> Result<Value, RpcError> {
    answer(methods::CONNECT_MODELS, connect::set_models(call, params.on).await)
}

/// `outcome` written as `method`'s result.
fn answer(method: &str, outcome: Result<ConnectResult, RpcError>) -> Result<Value, RpcError> {
    result(method, &outcome?)
}
