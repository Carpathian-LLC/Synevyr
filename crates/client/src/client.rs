//! A connection to the daemon: negotiate once, then make typed calls.

mod accounts;
mod chat;
mod hooks;
mod integrations;
mod memories;
mod playbooks;
mod runs;
mod skills;
mod suggestions;
#[cfg(test)]
mod tests;
mod tools;
mod workspaces;

use std::future::Future;

use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use synevyr_protocol::message::{MAX_LINE, Outcome, decode, encode, to_value};
use synevyr_protocol::methods::{
    self, AddProviderParams, CancelParams, CatalogResult, ModelsResult, ProviderInfo,
    ProvidersResult, RemoveProviderParams, RemoveWorkflowParams, RunChangedParams,
    SaveWorkflowParams, StatusResult, VersionParams, VersionResult, WorkflowInfo, WorkflowsResult,
};
use synevyr_protocol::version::SUPPORTED;
use synevyr_protocol::{Home, Message, Notification, Request, RequestId, Response};
use tokio::io::{AsyncWriteExt, ReadHalf, WriteHalf};
use tokio_util::codec::{FramedRead, LinesCodec};

use crate::ClientError;
use crate::transport::{self, Duplex};

/// An open, negotiated connection to the daemon.
pub struct Client {
    lines: FramedRead<ReadHalf<Box<dyn Duplex>>, LinesCodec>,
    writer: WriteHalf<Box<dyn Duplex>>,
    next_id: u64,
    version: VersionResult,
}

impl Client {
    /// Connects to the daemon serving `home` and negotiates a protocol version. `client`
    /// names this program and its version, such as `synevyr-cli/0.1.0`.
    ///
    /// # Errors
    ///
    /// Fails when no daemon is running, or the daemon shares no protocol version with this
    /// client.
    pub async fn connect(home: &Home, client: &str) -> Result<Self, ClientError> {
        Self::over(transport::open(&home.endpoint()?).await?, client).await
    }

    /// Negotiates over an already open stream.
    ///
    /// # Errors
    ///
    /// Fails when the daemon shares no protocol version with this client.
    pub async fn over(stream: Box<dyn Duplex>, client: &str) -> Result<Self, ClientError> {
        let (read, writer) = tokio::io::split(stream);
        let lines = FramedRead::new(read, LinesCodec::new_with_max_length(MAX_LINE));
        let placeholder =
            VersionResult { version: synevyr_protocol::version::CURRENT, daemon: String::new() };
        let mut connection = Self { lines, writer, next_id: 1, version: placeholder };
        let offer = VersionParams { client: client.to_owned(), versions: SUPPORTED.to_vec() };
        connection.version = connection.call(methods::PROTOCOL_VERSION, &offer).await?;
        Ok(connection)
    }

    /// The version this connection speaks and the daemon's release.
    #[must_use]
    pub fn version(&self) -> &VersionResult {
        &self.version
    }

    /// Calls `method` and waits for its result, ignoring notifications meant for other calls.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks or the daemon answers with an error.
    pub async fn call<P: Serialize, R: DeserializeOwned>(
        &mut self,
        method: &str,
        params: &P,
    ) -> Result<R, ClientError> {
        let id = self.send(method, params).await?;
        loop {
            if let Message::Response(response) = self.next_message().await?
                && answers(&response, &id)
            {
                return outcome(method, response);
            }
        }
    }

    /// Calls `method` and hands each `N` notification for it to `on_note` until it answers.
    /// When `cancel` resolves first, the daemon is told to stop the call.
    async fn stream<P: Serialize, N: ForRequest, R: DeserializeOwned>(
        &mut self,
        method: &str,
        params: &P,
        mut on_note: impl FnMut(N),
        cancel: impl Future<Output = ()>,
    ) -> Result<R, ClientError> {
        let id = self.send(method, params).await?;
        tokio::pin!(cancel);
        let mut cancel_sent = false;
        loop {
            let next = if cancel_sent {
                Some(self.next_message().await)
            } else {
                tokio::select! {
                    () = &mut cancel => None,
                    message = self.next_message() => Some(message),
                }
            };
            let Some(message) = next else {
                self.notify(methods::CANCEL, &CancelParams { id: id.clone() }).await?;
                cancel_sent = true;
                continue;
            };
            match message? {
                Message::Notification(arrived) if arrived.method == N::METHOD => {
                    let params: N = decode(N::METHOD, arrived.params)?;
                    if params.request() == &id {
                        on_note(params);
                    }
                }
                Message::Response(response) if answers(&response, &id) => {
                    return outcome(method, response);
                }
                Message::Request(_) | Message::Notification(_) | Message::Response(_) => {}
            }
        }
    }

    /// The daemon's version, uptime and provider count.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn status(&mut self) -> Result<StatusResult, ClientError> {
        self.call(methods::DAEMON_STATUS, &json!({})).await
    }

    /// Every AI platform the daemon can connect to.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn catalog(&mut self) -> Result<CatalogResult, ClientError> {
        self.call(methods::PROVIDER_CATALOG, &json!({})).await
    }

    /// Connects a provider.
    ///
    /// # Errors
    ///
    /// Fails with the daemon's reason when the provider can't be added, with
    /// [`synevyr_protocol::RpcError::field`] pointing at the param to fix when there is one.
    pub async fn add_provider(
        &mut self,
        params: &AddProviderParams,
    ) -> Result<ProviderInfo, ClientError> {
        self.call(methods::PROVIDER_ADD, params).await
    }

    /// Every connected provider.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn providers(&mut self) -> Result<ProvidersResult, ClientError> {
        self.call(methods::PROVIDER_LIST, &json!({})).await
    }

    /// Disconnects a provider and deletes its key.
    ///
    /// # Errors
    ///
    /// Fails when no provider has that name.
    pub async fn remove_provider(&mut self, name: &str) -> Result<(), ClientError> {
        let params = RemoveProviderParams { name: name.to_owned() };
        self.call::<_, serde_json::Value>(methods::PROVIDER_REMOVE, &params).await.map(drop)
    }

    /// Every model the connected providers offer, asked afresh.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn models(&mut self) -> Result<ModelsResult, ClientError> {
        self.call(methods::MODEL_LIST, &json!({})).await
    }

    /// Saves a workflow: a new one when `params.replaces` is `None`, otherwise an edit of the
    /// saved workflow it names, renamed when the names differ.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` saying what's wrong with the workflow, or `WORKFLOW_EXISTS`
    /// when another workflow holds its name, with [`synevyr_protocol::RpcError::field`]
    /// pointing at the param to fix.
    pub async fn save_workflow(
        &mut self,
        params: &SaveWorkflowParams,
    ) -> Result<WorkflowInfo, ClientError> {
        self.call(methods::WORKFLOW_SAVE, params).await
    }

    /// Every workflow with its most recent run.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn workflows(&mut self) -> Result<WorkflowsResult, ClientError> {
        self.call(methods::WORKFLOW_LIST, &json!({})).await
    }

    /// Deletes a workflow, keeping its runs.
    ///
    /// # Errors
    ///
    /// Fails when no workflow has that name.
    pub async fn remove_workflow(&mut self, name: &str) -> Result<(), ClientError> {
        let params = RemoveWorkflowParams { name: name.to_owned() };
        self.call::<_, serde_json::Value>(methods::WORKFLOW_REMOVE, &params).await.map(drop)
    }

    async fn send<P: Serialize>(
        &mut self,
        method: &str,
        params: &P,
    ) -> Result<RequestId, ClientError> {
        let id = RequestId::Number(self.next_id);
        self.next_id += 1;
        let request = Request::new(id.clone(), method, to_value(method, params)?);
        self.write(&encode(&request)?).await?;
        Ok(id)
    }

    async fn notify<P: Serialize>(&mut self, method: &str, params: &P) -> Result<(), ClientError> {
        let note = Notification::new(method, to_value(method, params)?);
        self.write(&encode(&note)?).await
    }

    async fn write(&mut self, line: &str) -> Result<(), ClientError> {
        self.writer.write_all(line.as_bytes()).await.map_err(|error| {
            if error.kind() == std::io::ErrorKind::BrokenPipe {
                ClientError::Closed
            } else {
                ClientError::Io(error)
            }
        })
    }

    async fn next_message(&mut self) -> Result<Message, ClientError> {
        match self.lines.next().await {
            Some(Ok(line)) => Ok(Message::parse(&line)?),
            Some(Err(error)) => Err(ClientError::Io(std::io::Error::other(error))),
            None => Err(ClientError::Closed),
        }
    }
}

/// Whether `response` answers request `id`. The daemon answers without an id only when it
/// couldn't read the request. The only request this client sends while another is open is a
/// conversation's `tool.decide`, which the daemon can always read, so an answer without an id
/// is the open request's.
fn answers(response: &Response, id: &RequestId) -> bool {
    response.id.as_ref().is_none_or(|answered| answered == id)
}

fn outcome<R: DeserializeOwned>(method: &str, response: Response) -> Result<R, ClientError> {
    match response.outcome {
        Outcome::Result(value) => Ok(decode(method, value)?),
        Outcome::Error(error) => Err(ClientError::Rpc(error)),
    }
}

/// A notification that belongs to one request.
trait ForRequest: DeserializeOwned {
    /// The notification's method name.
    const METHOD: &'static str;
    fn request(&self) -> &RequestId;
}

impl ForRequest for RunChangedParams {
    const METHOD: &'static str = methods::RUN_CHANGED;
    fn request(&self) -> &RequestId {
        &self.request
    }
}

impl ForRequest for methods::IntegrationProgressParams {
    const METHOD: &'static str = methods::INTEGRATION_PROGRESS;
    fn request(&self) -> &RequestId {
        &self.request
    }
}

impl ForRequest for methods::SignInProgressParams {
    const METHOD: &'static str = methods::ACCOUNT_PROGRESS;
    fn request(&self) -> &RequestId {
        &self.request
    }
}

impl ForRequest for methods::HookNotifiedParams {
    const METHOD: &'static str = methods::HOOK_NOTIFIED;
    fn request(&self) -> &RequestId {
        &self.request
    }
}

/// What [`Client::stream`] waits on for a call that sends no notifications but can be
/// cancelled. No notification has an empty method, so none matches.
#[derive(Deserialize)]
struct NoNotes {
    request: RequestId,
}

impl ForRequest for NoNotes {
    const METHOD: &'static str = "";
    fn request(&self) -> &RequestId {
        &self.request
    }
}
