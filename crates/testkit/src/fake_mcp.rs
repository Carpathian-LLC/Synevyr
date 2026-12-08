//! Stand-ins for MCP servers that speak over stdin and stdout.
//!
//! - [`ScriptedPeer`] is the server's end of an in-memory pipe, for tests that script every
//!   message by hand.
//! - The fake server is a whole process. A test binary starts itself again with
//!   [`fake_server_command`], and the entry test it names calls [`serve_fake_mcp_if_asked`],
//!   which turns that copy into the server. No other program is needed, on any platform.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf};
use tokio::io::{WriteHalf, duplex, split};

/// How many bytes the in-memory pipe holds before a writer waits.
const PIPE_CAPACITY: usize = 64 * 1024;

/// The variable that tells a copy of the test binary which fake to be.
const SCENARIO: &str = "SYNEVYR_FAKE_MCP";

/// A server that speaks the 2025-06-18 protocol and offers the `echo`, `crash` and `spawn`
/// tools. `echo` returns its `text` argument, or the value of the environment variable its
/// `variable` argument names, and marks the result an error when its `fail` argument is true.
const SERVER: &str = "server";

/// A process that runs until it's killed, started by the `spawn` tool.
const SLEEPER: &str = "sleeper";

/// The version the fake server speaks.
const FAKE_VERSION: &str = "2025-06-18";

/// The variable naming more tools for the fake server to list, by name with commas between,
/// such as `fetch,read/file`. Each answers as `echo` does. Set it in the server's environment
/// to offer a tool whose name collides with another.
pub const EXTRA_TOOLS: &str = "SYNEVYR_FAKE_MCP_EXTRA_TOOLS";

/// The variable naming another environment variable whose value the fake server writes to
/// stderr before it exits with [`CRASH_CODE`], when asked for its tools, as a server that
/// stops on a token it can't use does. Set it in the server's environment.
pub const LISTING_FAILS: &str = "SYNEVYR_FAKE_MCP_LISTING_FAILS";

/// The code the fake server exits with when the `crash` tool is called.
pub const CRASH_CODE: i32 = 3;

/// The last line the fake server writes to stderr before it crashes.
pub const CRASH_LINE: &str = "fake-mcp: out of disk space";

/// JSON-RPC's code for a method the server doesn't have.
const METHOD_NOT_FOUND: i64 = -32_601;

/// The server's end of an in-memory MCP conversation. A test reads what the client sent and
/// writes what the server says, one JSON line at a time. Dropping it closes the pipe, which
/// the client sees as the server exiting.
pub struct ScriptedPeer {
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    writer: WriteHalf<DuplexStream>,
}

impl ScriptedPeer {
    /// A scripted server and the client's end of its pipe.
    #[must_use]
    pub fn connect() -> (Self, DuplexStream) {
        let (client, server) = duplex(PIPE_CAPACITY);
        let (read, writer) = split(server);
        (Self { lines: BufReader::new(read).lines(), writer }, client)
    }

    /// The next message the client sent, or `None` once the client closed its side.
    ///
    /// # Errors
    ///
    /// Fails when the pipe breaks or the client sent a line that isn't JSON.
    pub async fn next(&mut self) -> io::Result<Option<Value>> {
        while let Some(line) = self.lines.next_line().await? {
            if !line.trim().is_empty() {
                return serde_json::from_str(&line).map(Some).map_err(io::Error::other);
            }
        }
        Ok(None)
    }

    /// The next message, which must be a request or notification for `method`.
    ///
    /// # Errors
    ///
    /// Fails when the client closed first or sent something else.
    pub async fn receive(&mut self, method: &str) -> io::Result<Value> {
        let message = self.next().await?.ok_or_else(|| {
            io::Error::other(format!("the client closed before sending {method}"))
        })?;
        if message.get("method").and_then(Value::as_str) == Some(method) {
            Ok(message)
        } else {
            Err(io::Error::other(format!("expected {method}, got {message}")))
        }
    }

    /// Writes one message.
    ///
    /// # Errors
    ///
    /// Fails when the client closed its side.
    pub async fn send(&mut self, message: &Value) -> io::Result<()> {
        self.send_raw(&format!("{message}\n")).await
    }

    /// Writes `text` exactly as given, for output that isn't a message.
    ///
    /// # Errors
    ///
    /// Fails when the client closed its side.
    pub async fn send_raw(&mut self, text: &str) -> io::Result<()> {
        self.writer.write_all(text.as_bytes()).await
    }

    /// Answers `request` with `result`.
    ///
    /// # Errors
    ///
    /// Fails when the client closed its side.
    pub async fn reply(&mut self, request: &Value, result: Value) -> io::Result<()> {
        self.send(&json!({ "jsonrpc": "2.0", "id": request.get("id"), "result": result })).await
    }

    /// Answers `request` with an error carrying `code`, `message` and `data`.
    ///
    /// # Errors
    ///
    /// Fails when the client closed its side.
    pub async fn fail(
        &mut self,
        request: &Value,
        code: i64,
        message: &str,
        data: Value,
    ) -> io::Result<()> {
        let error = json!({ "code": code, "message": message, "data": data });
        self.send(&json!({ "jsonrpc": "2.0", "id": request.get("id"), "error": error })).await
    }
}

/// How to start the current test binary as the fake server.
#[derive(Debug, Clone)]
pub struct FakeServerCommand {
    /// The test binary's absolute path.
    pub program: PathBuf,
    /// The arguments that run only the entry test.
    pub args: Vec<String>,
    /// The variable that makes the entry test serve.
    pub env: Vec<(String, String)>,
}

/// The command that starts this test binary as the fake server. `entry` is the full path of
/// a test that calls [`serve_fake_mcp_if_asked`], such as `integrations::stdio::tests::entry`.
///
/// # Errors
///
/// Fails when the test binary's own path can't be read.
pub fn fake_server_command(entry: &str) -> io::Result<FakeServerCommand> {
    let args = ["--exact", entry, "--nocapture", "--quiet", "--test-threads=1"];
    Ok(FakeServerCommand {
        program: std::env::current_exe()?,
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: vec![(SCENARIO.to_owned(), SERVER.to_owned())],
    })
}

/// Becomes the fake server and exits, when this process was started by
/// [`fake_server_command`]. Otherwise returns at once, so the entry test passes in a normal run.
pub fn serve_fake_mcp_if_asked() {
    match std::env::var(SCENARIO).as_deref() {
        Ok(SERVER) => std::process::exit(serve().map_or(1, |()| 0)),
        Ok(SLEEPER) => loop {
            std::thread::park();
        },
        Ok(_) | Err(_) => {}
    }
}

/// Answers requests from stdin until it closes. The test harness has already printed a line
/// that isn't JSON, which the client must skip.
fn serve() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(io::stderr(), "fake-mcp: ready")?;
    for line in io::stdin().lock().lines() {
        let Ok(message) = serde_json::from_str::<Value>(&line?) else { continue };
        let (Some(id), Some(method)) = (message.get("id"), message.get("method")) else {
            continue;
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let (key, value) = answer(method.as_str().unwrap_or_default(), &params)?;
        writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": id, key: value }))?;
        out.flush()?;
    }
    Ok(())
}

fn answer(method: &str, params: &Value) -> io::Result<(&'static str, Value)> {
    let result = match method {
        "initialize" => json!({
            "protocolVersion": FAKE_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fake-mcp", "version": "1.0.0" },
        }),
        "tools/list" => {
            if let Ok(variable) = std::env::var(LISTING_FAILS) {
                let value = std::env::var(variable).unwrap_or_default();
                writeln!(io::stderr(), "fake-mcp: the token {value} was refused")?;
                std::process::exit(CRASH_CODE);
            }
            let extra = std::env::var(EXTRA_TOOLS).unwrap_or_default();
            let names = ["echo", "crash", "spawn"].into_iter().chain(extra.split(','));
            let tools: Vec<Value> = names
                .filter(|name| !name.is_empty())
                .map(|name| json!({ "name": name, "inputSchema": { "type": "object" } }))
                .collect();
            json!({ "tools": tools })
        }
        "tools/call" => call(params)?,
        "ping" => json!({}),
        _ => {
            let error = json!({ "code": METHOD_NOT_FOUND, "message": "no such method" });
            return Ok(("error", error));
        }
    };
    Ok(("result", result))
}

fn call(params: &Value) -> io::Result<Value> {
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let text = match params.get("name").and_then(Value::as_str).unwrap_or_default() {
        "crash" => {
            writeln!(io::stderr(), "fake-mcp: writing the report")?;
            writeln!(io::stderr(), "{CRASH_LINE}")?;
            std::process::exit(CRASH_CODE);
        }
        "spawn" => {
            let child = Command::new(std::env::current_exe()?)
                .args(std::env::args_os().skip(1))
                .env(SCENARIO, SLEEPER)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()?;
            format!("started {}", child.id())
        }
        _ => echoed(&arguments),
    };
    let failed = arguments.get("fail").and_then(Value::as_bool).unwrap_or_default();
    Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
}

/// What the `echo` tool returns: the value of the environment variable `variable` names, or
/// else `text`.
fn echoed(arguments: &Value) -> String {
    let Some(variable) = arguments.get("variable").and_then(Value::as_str) else {
        return arguments.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
    };
    match std::env::var(variable) {
        Ok(value) => value,
        Err(_) => format!("{variable} is not set"),
    }
}
