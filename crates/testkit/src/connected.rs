//! A daemon with a fake provider or a fake Carpathian and a client of it: where a test of a
//! chat, a run or a Carpathian account starts.

#![expect(
    clippy::unwrap_used,
    reason = "a fixture fails the test with a panic when its setup fails, so callers share no \
              error type (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::methods::{CreateWorkspaceParams, Wire};

use crate::fake_provider::PRESET;
use crate::{FakeCarpathian, FakeProvider, Reply, TestDaemon};

/// The id of the workspace [`connected_daemon`] and [`connected_daemon_through`] make, which a
/// chat names, since the daemon refuses a chat with none.
pub const WORKSPACE: u64 = 1;

/// Makes the workspace a test's chats work in through `client`, and checks it has the id
/// [`WORKSPACE`].
///
/// # Panics
///
/// When the daemon refuses it, or gives it another id because the daemon already had one.
pub async fn make_workspace(client: &mut Client) {
    let params = CreateWorkspaceParams { name: "Project".into(), description: String::new() };
    let made = client.create_workspace(&params).await.unwrap();
    assert_eq!(made.id, WORKSPACE, "the test's workspace has another id");
}

/// A fresh daemon with the workspace [`WORKSPACE`] that signs in at a new [`FakeCarpathian`], a
/// client of it, and the fake. Bind the daemon to a name such as `_daemon`, not `_`, or it stops
/// at once.
///
/// # Panics
///
/// When the daemon or the fake can't start.
pub async fn carpathian_daemon() -> (TestDaemon, Client, FakeCarpathian) {
    let carpathian = FakeCarpathian::start().await.unwrap();
    let daemon = TestDaemon::start_with_carpathian(carpathian.issuer()).await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    (daemon, client, carpathian)
}

/// A fresh daemon with the workspace [`WORKSPACE`], a client of it, and a fake that speaks
/// OpenAI's format, lists `models` and answers with `reply`, added as
/// [`FakeProvider::add_to`] adds one. Bind the daemon to a name such as `_daemon`, not `_`, or
/// it stops at once.
///
/// # Panics
///
/// When the daemon or the fake can't start, or the daemon refuses the fake.
pub async fn connected_daemon(models: &[&str], reply: Reply) -> (TestDaemon, Client, FakeProvider) {
    let fake = FakeProvider::start(Wire::OpenAi, models, reply).await.unwrap();
    connected_daemon_through(fake, PRESET, None, None).await
}

/// A fresh daemon with the workspace [`WORKSPACE`], a client of it, and `fake` added through
/// the catalog preset `catalog`, under `name` and with `key`, as
/// [`FakeProvider::add_through`] adds one.
///
/// # Panics
///
/// When the daemon can't start or refuses the fake or the workspace.
pub async fn connected_daemon_through(
    fake: FakeProvider,
    catalog: &str,
    name: Option<&str>,
    key: Option<&str>,
) -> (TestDaemon, Client, FakeProvider) {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    fake.add_through(&mut client, catalog, name, key).await.unwrap();
    make_workspace(&mut client).await;
    (daemon, client, fake)
}
