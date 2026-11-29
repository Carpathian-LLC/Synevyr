# Function index

Every public function in `crates/`, by file. `cargo xtask index` generates this file from the source, so never edit it by hand: `cargo xtask check` fails when it doesn't match.

## `crates/app/src/backend.rs`

- `Backend::start`: Uses the daemon already serving `home`, or starts one in this process with `secrets` as its key store.
- `Backend::runs_its_own_daemon`: Whether this app started the daemon it uses.
- `Backend::shut_down`: Stops the daemon this app started, if it started one, once its connections close.
- `Backend::status`: (no doc comment)
- `Backend::catalog`: (no doc comment)
- `Backend::providers`: (no doc comment)
- `Backend::add_provider`: (no doc comment)
- `Backend::remove_provider`: (no doc comment)
- `Backend::models`: (no doc comment)
- `Backend::ask`: Streams the answer to `params` through `on_piece` until it ends or [`Self::cancel`] is called with the same `request`.
- `Backend::workflows`: Every workflow with its most recent run.
- `Backend::save_workflow`: (no doc comment)
- `Backend::remove_workflow`: (no doc comment)
- `Backend::run_workflow`: Starts a run with this app as its controller.
- `Backend::runs`: (no doc comment)
- `Backend::run`: (no doc comment)
- `Backend::watch_run`: Passes run `run` to `on_change` now and on every change until it finishes or waits, or until [`Self::cancel`] is called with the same `request`.
- `Backend::approve_run`: (no doc comment)
- `Backend::cancel_run`: (no doc comment)
- `Backend::cancel`: Stops the answer or watch streaming for `request`. Unknown or finished requests are ignored.

## `crates/app/src/commands.rs`

- `status`: (no doc comment)
- `runs_its_own_daemon`: Whether the daemon runs inside this app, and so stops when the window closes.
- `catalog`: (no doc comment)
- `providers`: (no doc comment)
- `add_provider`: (no doc comment)
- `remove_provider`: (no doc comment)
- `models`: (no doc comment)
- `ask`: (no doc comment)
- `workflows`: (no doc comment)
- `save_workflow`: (no doc comment)
- `remove_workflow`: (no doc comment)
- `run_workflow`: (no doc comment)
- `runs`: (no doc comment)
- `run`: (no doc comment)
- `watch_run`: (no doc comment)
- `approve_run`: (no doc comment)
- `cancel_run`: (no doc comment)
- `cancel`: (no doc comment)

## `crates/cli/src/commands.rs`

- `daemon`: `synevyr daemon`: serves until Ctrl-C.
- `status`: `synevyr status`.
- `catalog`: `synevyr provider catalog`.
- `add_provider`: `synevyr provider add`. A hosted platform's key comes from a hidden prompt, or from standard input with `--key-stdin`, never from the command line where `ps` would show it.
- `providers`: `synevyr provider list`.
- `remove_provider`: `synevyr provider remove`.
- `models`: `synevyr models`.
- `ask`: `synevyr ask`: streams the answer, then names the model that gave it.

## `crates/cli/src/output.rs`

- `line`: Prints one line.
- `piece`: Prints a piece of a streamed reply as it arrives, with no newline.
- `columns`: Prints rows as aligned columns, the first row as the header.
- `failure`: Reports the error that stopped the command.

## `crates/client/src/client.rs`

- `Client::connect`: Connects to the daemon serving `home` and negotiates a protocol version. `client` names this program and its version, such as `synevyr-cli/0.1.0`.
- `Client::over`: Negotiates over an already open stream.
- `Client::version`: The version this connection speaks and the daemon's release.
- `Client::call`: Calls `method` and waits for its result, ignoring notifications meant for other calls.
- `Client::complete`: Sends a conversation to be routed and answered. Each piece of the reply goes to `on_delta` as it arrives. When `cancel` resolves first, the daemon is told to stop, and the call ends with its `CANCELLED` error.
- `Client::watch_run`: Follows run `run`: `on_change` gets the run now and after every change, until it finishes or waits for approval, which is what the call returns. When `cancel` resolves first, the watch stops with `CANCELLED` and the run carries on.
- `Client::status`: The daemon's version, uptime and provider count.
- `Client::catalog`: Every AI platform the daemon can connect to.
- `Client::add_provider`: Connects a provider.
- `Client::providers`: Every connected provider.
- `Client::remove_provider`: Disconnects a provider and deletes its key.
- `Client::models`: Every model the connected providers offer, asked afresh.
- `Client::save_workflow`: Saves a workflow, replacing one of the same name.
- `Client::workflows`: Every workflow with its most recent run.
- `Client::remove_workflow`: Deletes a workflow, keeping its runs.
- `Client::run_workflow`: Starts a run of `workflow` on `input`, with this client as its controller.
- `Client::runs`: The most recent runs, newest first, of `workflow` or of every workflow.
- `Client::run`: One run with every step.
- `Client::approve_run`: Approves, or with `approve` false rejects, the step run `run` is waiting on.
- `Client::cancel_run`: Stops run `run`. A finished run is left as it is.

## `crates/client/src/error.rs`

- `ClientError::rpc`: The daemon's error, when the daemon answered with one.

## `crates/client/src/transport.rs`

- `open`: Connects to the daemon listening at `endpoint`.

## `crates/daemon/src/catalog.rs`

- `find`: The preset with `id`.
- `entries`: Every preset as the protocol carries it.

## `crates/daemon/src/connection.rs`

- `serve`: Serves one connection until the client disconnects or `shutdown` fires. Every request still running when the connection ends is cancelled, so a vanished client stops its upstream work.

## `crates/daemon/src/context.rs`

- `send_notification`: Writes a notification to `out`, dropping it when the connection is gone.
- `Shared::endpoint`: The endpoint for a stored provider, with its key read from the keychain.
- `lock`: Locks `mutex`. Every critical section in the daemon is one complete map or value update, so a lock poisoned by a panic still guards consistent data.
- `params`: Reads a method's parameters.
- `result`: Writes a method's result.
- `internal`: A failure the caller can't fix.
- `cancelled`: The request was cancelled before it finished.
- `failed`: A provider call failed, named for the platform.

## `crates/daemon/src/engine.rs`

- `Engine::subscribe`: A receiver of the number of every run that changes from now on.
- `Engine::cancel`: Stops run `id`. Returns `false` when it isn't being driven.
- `Engine::decide`: Delivers a decision to run `id`'s approval step and returns that step's position, or `None` when no step is waiting.
- `Engine::load_run`: Run `id` as stored, with the output its running step has streamed so far, or `None` when there's no such run.
- `start`: Starts driving run `id` through `steps` from `input`, in the background. The run stops when it ends, is cancelled, or the daemon stops.

## `crates/daemon/src/handlers.rs`

- `dispatch`: Handles one request after the connection has negotiated a version.
- `negotiate`: Agrees on a protocol version, the one call allowed before negotiation. Returns the result and the name the client gave itself.

## `crates/daemon/src/listener.rs`

- `Daemon::bind`: Creates the home folder, claims the socket, then opens and migrates the state store. The socket comes first because opening the store repairs runs left going, which would fail the live runs of a daemon already serving `home`.
- `Daemon::endpoint`: Where clients connect.
- `Daemon::run`: Serves connections until `shutdown` resolves, then cancels every request and run in flight, waits for each connection and run to record how it ended, and removes the socket.

## `crates/daemon/src/names.rs`

- `is_valid`: Whether `name` can name a provider: 1 to 32 characters of `a-z`, `0-9` and `-`, starting with a letter.

## `crates/daemon/src/provider_admin.rs`

- `add`: Connects a provider: checks the request, probes the provider for its models, then stores the provider and its key. Nothing is stored unless the probe succeeds.
- `list`: Every configured provider.
- `remove`: Disconnects a provider and deletes its key from the keychain.
- `models`: Asks every provider for its models at once and records what each reports. A provider that doesn't answer keeps its last known models and is listed as unreachable.

## `crates/daemon/src/providers/anthropic.rs`

- `models_request`: `GET /v1/models`.
- `complete_request`: `POST /v1/messages`, streaming. System messages become the `system` field, since the API takes instructions there rather than in the conversation.
- `parse_event`: One streamed event: text from `content_block_delta`, the end at `message_stop`.

## `crates/daemon/src/providers/gemini.rs`

- `models_request`: `GET /v1beta/models`.
- `parse_models`: The ids of the models that can chat, without the `models/` prefix.
- `complete_request`: `POST /v1beta/models/{model}:streamGenerateContent?alt=sse`. Gemini calls the assistant `model` and takes system messages as `systemInstruction`.
- `parse_event`: One streamed chunk: the text of every part of the first candidate.

## `crates/daemon/src/providers/openai.rs`

- `models_request`: `GET /models`.
- `parse_models`: The model ids in a `{"data": [{"id": ...}]}` list.
- `complete_request`: `POST /chat/completions`, streaming.
- `parse_event`: One streamed chunk: `choices[0].delta.content`, or `[DONE]`.

## `crates/daemon/src/providers/sse.rs`

- `Parser::feed`: Adds `bytes` and returns every event they complete.

## `crates/daemon/src/providers.rs`

- `http_client`: The HTTP client every provider call shares, so connections are reused. It never follows a redirect, since a followed redirect carries the key headers to wherever it points, plain `http://` included.
- `list_models`: Asks `endpoint` which models it serves, sorted and without duplicates.
- `complete`: Streams `model`'s reply to `messages`, passing each piece to `on_text` as it arrives, and returns the whole reply. Dropping the future closes the connection, which is how a cancelled request stops the provider's work too.

## `crates/daemon/src/router.rs`

- `resolve`: Picks the route for a request naming `requested`, among `providers`, sorted by name.

## `crates/daemon/src/runs.rs`

- `list`: The most recent runs, newest first.
- `get`: One run with every step, including what its running step has streamed so far.
- `watch`: Sends the run as `run.changed` now and on every change, and answers with it once it finishes or waits for approval.
- `approve`: Approves or rejects the step run `run` is waiting on, and answers once the run has moved on: past that step after an approval, finished after a rejection. A later approval step the run reaches doesn't hold the answer back.
- `cancel`: Stops run `run`, and answers once it has recorded how it ended. A finished run is left as it is.

## `crates/daemon/src/secrets.rs`

- `Secret::new`: Wraps `value`.
- `Secret::expose`: The value, for the one place that sends it to its provider.
- `KeychainStore::for_home`: The keychain entries belonging to `home`.
- `provider_account`: The account a provider's key is stored under.

## `crates/daemon/src/session.rs`

- `complete`: Routes `request` to a model and streams the reply as `session.delta` notifications, then answers with the whole reply. Cancelling the request drops the provider connection, so the provider stops generating too.
- `answer`: Routes `messages` to `model`, or the only model when `None`, passing each piece of the reply to `on_text` as it arrives. Dropping the future drops the provider connection.

## `crates/daemon/src/state/runs.rs`

- `Store::start_run`: Records a new run of `workflow` with every step pending, and returns it.
- `Store::begin_step`: Marks step `position` of run `id` as started, `Running` or `Waiting`, and the run with it.
- `Store::end_step`: Records how step `position` of run `id` ended. A step that finished sets a waiting run back to running; a failed one leaves the run for [`Self::finish_run`] to end.
- `Store::finish_run`: Ends run `id` with `status`, and skips every step it never reached.
- `Store::run_info`: One run with every step, or `None` when there is no run with that number.
- `Store::runs`: The most recent runs, newest first, of `workflow` or of every workflow.

## `crates/daemon/src/state/workflows.rs`

- `Store::save_workflow`: Saves `spec`, replacing the workflow of the same name, and returns it as stored.
- `Store::workflows`: Every workflow, by name, with its most recent run.
- `Store::workflow`: One workflow's steps, or `None` when no workflow has that name.
- `Store::remove_workflow`: Deletes a workflow, keeping its runs. Returns `false` when there was none by that name.

## `crates/daemon/src/state.rs`

- `Store::open`: Opens the store at `path`, creating it and running every pending migration.
- `Store::in_memory`: A store held in memory, for tests.
- `Store::providers`: Every provider, by name, with its models.
- `Store::insert_provider`: Adds `row` and its models. Returns `false` when a provider with that name exists.
- `Store::replace_models`: Replaces the models `provider` offers. A provider that no longer exists is left alone.
- `Store::remove_provider`: Removes a provider and its models. Returns `false` when there was none by that name.

## `crates/daemon/src/workflows.rs`

- `save`: Checks `spec` and saves it, replacing the workflow of the same name.
- `list`: Every workflow with its most recent run.
- `remove`: Deletes a workflow and keeps its runs.
- `run`: Starts a run, with the calling client as its controller, and answers at once.

## `crates/protocol/src/home.rs`

- `Home::at`: The home at `root`.
- `Home::discover`: The current user's default home: `~/Library/Application Support/ai.Carpathian.Synevyr` on macOS, `%LOCALAPPDATA%\Carpathian\Synevyr\data` on Windows, `~/.local/share/synevyr` on Linux.
- `Home::root`: The folder itself.
- `Home::state_file`: The state store the daemon owns.
- `Home::endpoint`: Where the daemon listens: a socket file on Unix, a named pipe on Windows. The pipe name carries a hash of the home folder, since pipes live in one machine-wide namespace.
- `Home::fingerprint`: A stable hash of the home folder's path, the same on every run and in every SDK.

## `crates/protocol/src/message.rs`

- `ErrorCode::name`: The constant's name, as the method index and SDKs spell it.
- `RpcError::new`: An error with a code and a message.
- `RpcError::with_data`: The same error, carrying `data` for the client.
- `Request::new`: A request for `method` with `params`.
- `Notification::new`: A notification for `method` with `params`.
- `Response::ok`: A successful response to `id`.
- `Response::err`: A failed response to `id`, or to an unreadable request when `id` is `None`.
- `Message::parse`: Reads one line off the wire.
- `encode`: One message as a line ready for the wire, newline included.
- `decode`: Reads a method's typed parameters or result out of `value`.
- `to_value`: A method's typed parameters or result as a JSON value.

## `crates/protocol/src/methods/workflows.rs`

- `RunStatus::is_resting`: Whether the run has stopped changing until someone acts: finished, or waiting.

## `crates/protocol/src/pipe.rs`

- `OwnerOnly::new`: Builds the owner-only descriptor.
- `OwnerOnly::as_raw`: The attributes as the raw pointer pipe creation takes. Valid while `self` lives.
- `served_by_current_user`: Whether the process serving `pipe` runs as the same user as this one.

## `crates/protocol/src/version.rs`

- `negotiate`: The version both sides speak, given the versions a peer offers: the newest major both support, at the lower of the two minors. `None` when they share no major.

## `crates/testkit/src/daemon.rs`

- `TestDaemon::start`: Starts a daemon on a fresh temp home. It is accepting connections when this returns.
- `TestDaemon::home`: The home the daemon serves.
- `TestDaemon::secrets`: The in-memory key store the daemon writes to.
- `TestDaemon::client`: A fresh, negotiated connection.
- `TestDaemon::restart`: Stops the daemon and starts a new one on the same home and keys, as a reboot would.
- `TestDaemon::stop`: Stops the daemon and waits for it to finish, returning how its run ended.

## `crates/testkit/src/fake_provider.rs`

- `FakeProvider::start`: Starts a fake speaking `wire` that lists `models` and answers completions with `reply`.
- `FakeProvider::closed_address`: An address where nothing listens, for testing an unreachable provider.
- `FakeProvider::base_url`: The address to give `provider.add`, shaped the way each platform's base URL is.
- `FakeProvider::requests`: Every request received so far, oldest first.
- `FakeProvider::hung_up`: Waits until a client hangs up on a held reply: the proof a cancellation reached the provider.
- `FakeProvider::hold_model_listings`: From now on, holds every model listing open without answering until the client hangs up, as a provider that stops responding does.
- `FakeProvider::listing_held`: Waits until a model listing is being held open.

## `crates/testkit/src/http.rs`

- `read_request`: Reads one request. `None` when the client connected and left without sending one.
- `respond`: Writes a complete response with a body of known length.
- `start_stream`: Starts a streamed response whose body ends when the connection closes.

## Keywords

function index, public functions, search before writing, reuse, generated, xtask index
