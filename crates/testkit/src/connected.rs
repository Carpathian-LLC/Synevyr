//! A daemon with a fake provider or a fake Carpathian and a client of it: where a test of a
//! chat, a run or a Carpathian account starts.

#![expect(
    clippy::unwrap_used,
    reason = "a fixture fails the test with a panic when its setup fails, so callers share no \
              error type (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::methods::Wire;

use crate::fake_provider::PRESET;
use crate::{FakeCarpathian, FakeProvider, Reply, TestDaemon};

/// A fresh daemon that signs in at a new [`FakeCarpathian`], a client of it, and the fake.
/// Bind the daemon to a name such as `_daemon`, not `_`, or it stops at once.
///
/// # Panics
///
/// When the daemon or the fake can't start.
pub async fn carpathian_daemon() -> (TestDaemon, Client, FakeCarpathian) {
    let carpathian = FakeCarpathian::start().await.unwrap();
    let daemon = TestDaemon::start_with_carpathian(carpathian.issuer()).await.unwrap();
    let client = daemon.client().await.unwrap();
    (daemon, client, carpathian)
}

/// A fresh daemon, a client of it, and a fake that speaks OpenAI's format, lists `models` and
/// answers with `reply`, added as [`FakeProvider::add_to`] adds one. Bind the daemon to a
/// name such as `_daemon`, not `_`, or it stops at once.
///
/// # Panics
///
/// When the daemon or the fake can't start, or the daemon refuses the fake.
pub async fn connected_daemon(models: &[&str], reply: Reply) -> (TestDaemon, Client, FakeProvider) {
    let fake = FakeProvider::start(Wire::OpenAi, models, reply).await.unwrap();
    connected_daemon_through(fake, PRESET, None, None).await
}

/// A fresh daemon, a client of it, and `fake` added through the catalog preset `catalog`,
/// under `name` and with `key`, as [`FakeProvider::add_through`] adds one.
///
/// # Panics
///
/// When the daemon can't start or refuses the fake.
pub async fn connected_daemon_through(
    fake: FakeProvider,
    catalog: &str,
    name: Option<&str>,
    key: Option<&str>,
) -> (TestDaemon, Client, FakeProvider) {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    fake.add_through(&mut client, catalog, name, key).await.unwrap();
    (daemon, client, fake)
}
