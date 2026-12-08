//! A connection to the daemon: negotiate once, then make typed calls.

mod chat;
mod integrations;
mod memories;
mod playbooks;
mod skills;
#[cfg(test)]
mod tests;
mod tools;

use std::future::Future;

use futures_util::StreamExt;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use synevyr_protocol::message::{MAX_LINE, Outcome, decode, encode, to_value};
use synevyr_protocol::methods::{
    self, AddProviderParams, ApproveRunParams, CancelParams, CatalogResult, ListRunsParams,
    ModelsResult, ProviderInfo, ProvidersResult, RemoveProviderParams, RemoveWorkflowParams,
    RunChangedParams, RunInfo, RunParams, RunSummary, RunWorkflowParams, RunsResult,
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

    /// Follows run `run`: `on_change` gets the run now and after every change, until it
    /// finishes or waits for approval, which is what the call returns. When `cancel` resolves
    /// first, the watch stops with `CANCELLED` and the run carries on.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run, the watch is cancelled, or the connection breaks.
    pub async fn watch_run(
        &mut self,
        run: u64,
        mut on_change: impl FnMut(&RunInfo),
        cancel: impl Future<Output = ()>,
    ) -> Result<RunInfo, ClientError> {
        let on_note = |changed: RunChangedParams| on_change(&changed.run);
        self.stream(methods::RUN_WATCH, &RunParams { run }, on_note, cancel).await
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

    /// Starts a run of `workflow` on `input`, with this client as its controller.
    ///
    /// # Errors
    ///
    /// Fails when no workflow has that name, or with `INVALID_PARAMS` pointing at `/input` when
    /// the input is blank.
    pub async fn run_workflow(
        &mut self,
        workflow: &str,
        input: &str,
    ) -> Result<RunSummary, ClientError> {
        let params = RunWorkflowParams { workflow: workflow.to_owned(), input: input.to_owned() };
        self.call(methods::WORKFLOW_RUN, &params).await
    }

    /// The most recent runs, newest first, of `workflow` or of every workflow, with every older
    /// run of theirs still waiting for approval.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn runs(&mut self, workflow: Option<&str>) -> Result<RunsResult, ClientError> {
        let params = ListRunsParams { workflow: workflow.map(str::to_owned) };
        self.call(methods::RUN_LIST, &params).await
    }

    /// One run with every step.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run.
    pub async fn run(&mut self, run: u64) -> Result<RunInfo, ClientError> {
        self.call(methods::RUN_GET, &RunParams { run }).await
    }

    /// Approves, or with `approve` false rejects, the step run `run` is waiting on. When a
    /// model step's tool call is what waits, `true` runs the call and `false` declines it.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run or it isn't waiting.
    pub async fn approve_run(
        &mut self,
        run: u64,
        approve: bool,
    ) -> Result<RunSummary, ClientError> {
        self.call(methods::RUN_APPROVE, &ApproveRunParams { run, approve }).await
    }

    /// Stops run `run`. A finished run is left as it is.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run.
    pub async fn cancel_run(&mut self, run: u64) -> Result<RunSummary, ClientError> {
        self.call(methods::RUN_CANCEL, &RunParams { run }).await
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
