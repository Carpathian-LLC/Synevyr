//! Fixtures every Synevyr test shares, so no test file grows its own copy.
//!
//! - [`TestDaemon`]: a daemon in this process on a temp home, with keys kept in memory.
//!   [`fetched_python`] is the Python runtime `cargo xtask python` fetched, which every test
//!   daemon runs code on.
//! - [`FakeProvider`]: an HTTP server that streams any supported wire format the way its
//!   provider does, records what it was sent, and can hold a reply or a model listing open to
//!   test cancellation. [`FakeProvider::hung_up`] fails the test when no client hangs up on it
//!   in time, and [`FakeProvider::listing_held`] when no client asks it for its models,
//!   instead of hanging. [`FakeProvider::add_to`] adds it to a daemon through the `ollama`
//!   preset, and [`FakeProvider::add_through`] through any preset, name and key.
//!   [`Reply::calls_then_answers`] scripts a model that calls tools and then answers.
//! - [`connected_daemon`]: a daemon, a client of it and a fake provider added to it, where a
//!   test of a chat or a run starts. [`connected_daemon_through`] adds a fake on another wire
//!   format, through another preset, name or key.
//! - [`FakeSite`]: a website with the pages a test gives it, for testing a web fetch without
//!   the network.
//! - [`FakeCarpathian`]: Carpathian's authorization server and Synevyr API, checking what the
//!   daemon sends as the contract says Carpathian does. [`FakeCarpathian::approve`] and
//!   [`FakeCarpathian::decline`] play the browser, [`TestDaemon::start_with_carpathian`]
//!   starts a daemon that signs in at it, and [`CarpathianSettings`] takes it offline or
//!   changes its discovery document and token lifetime. Its relay carries remote connect's
//!   frames: [`FakeCarpathian::relay_send`] and [`FakeCarpathian::relay_next`].
//! - [`FakeBrowser`]: a browser on Carpathian's site that pairs with a computer and calls it
//!   through the relay, sealing and checking with the daemon's own crypto.
//! - [`ScriptedPeer`] and the fake stdio server: MCP servers over stdin and stdout, scripted
//!   message by message or run as a copy of the test binary.
//! - [`FakeMcpHttp`]: an MCP server over HTTP, in the modern or the older era. It can hold a
//!   tool listing or a tool call open. [`FakeMcpHttp::listing_held`] and
//!   [`FakeMcpHttp::call_held`] fail the test when none arrives in time, and
//!   [`FakeMcpHttp::call_dropped`] when no client hangs up on a held call, with the same limit
//!   as [`FakeProvider::hung_up`], instead of hanging.
//! - Readers of an outcome: [`refusal`], [`at`] and [`code`] for an error the daemon
//!   refused with, and [`refusal_with_message`] for its message too, [`watched`] for a run
//!   once it rests, [`conversed`] for each call a chat made, [`instructions_of`] for the
//!   system message a playbook opens with, [`tools_offered`] for the tools a model was
//!   offered, [`results_sent`] for the tool results it was sent, [`assert_names_no_command`]
//!   for text the app's window shows, and [`assert_says_what_to_do_next`] for an error that
//!   ends with the step to take.
//! - [`playbook_of`], [`model_play`] and [`wait_play`]: a playbook made of Plays, ready to
//!   save, [`run_of`]: a run of all its Plays, and [`workflow_of`]: a workflow of boxes that
//!   run playbooks.
//! - [`not_unicode`]: an argument or a variable's value no Unicode string can hold.
//!
//! Fixtures that start something return `Result` and leave unwrapping to the test. The
//! connected daemon is the exception: it panics when its setup fails, so the files that use
//! it share no error type. Readers of an outcome panic when it isn't the kind they read, and
//! every wait on a fake panics when what it waits for doesn't come within ten seconds,
//! because a panic is how a test fails (coding.md section 2).

mod connected;
mod daemon;
mod fake_browser;
mod fake_carpathian;
mod fake_mcp;
mod fake_mcp_http;
mod fake_provider;
mod fake_site;
mod http;
mod os_text;
mod outcome;
mod plays;
mod wait;

pub use connected::{
    WORKSPACE, carpathian_daemon, connected_daemon, connected_daemon_through, make_workspace,
};
pub use daemon::{TestDaemon, fetched_python};
pub use fake_browser::FakeBrowser;
pub use fake_carpathian::{
    APP_ID, CarpathianSettings, CarpathianVisit, FakeCarpathian, sample_content,
};
pub use fake_mcp::{
    CRASH_CODE, CRASH_LINE, EXTRA_TOOLS, FakeServerCommand, LISTING_FAILS, ScriptedPeer,
    fake_server_command, serve_fake_mcp_if_asked,
};
pub use fake_mcp_http::{FakeMcpHttp, HttpEra, McpVisit, SESSION_ID};
pub use fake_provider::{FakeProvider, INPUT_TOKENS, OUTPUT_TOKENS, Recorded, Reply, call};
pub use fake_site::{Compression, FakeSite, Page, Visit};
pub use os_text::not_unicode;
pub use outcome::{
    assert_names_no_command, assert_says_what_to_do_next, at, code, conversed, instructions_of,
    refusal, refusal_with_message, results_sent, tools_offered, watched,
};
pub use plays::{model_play, playbook_of, run_of, wait_play, workflow_of};
