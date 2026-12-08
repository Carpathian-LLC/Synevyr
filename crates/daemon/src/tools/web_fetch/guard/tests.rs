use std::net::IpAddr;

use reqwest::Url;

use super::{BlockReason, NetworkGuard, check_url_host, look_up};
use crate::tools::web_fetch::FetchError;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

/// Asserts the strict guard refuses each address for `reason`.
fn assert_blocked(addresses: &[&str], reason: BlockReason) {
    for address in addresses {
        assert_eq!(NetworkGuard::STRICT.check(ip(address)), Err(reason), "{address}");
    }
}

#[test]
fn check_loopback_is_refused() {
    assert_blocked(&["127.0.0.1", "127.255.255.254", "::1"], BlockReason::Loopback);
}

#[test]
fn check_private_ranges_are_refused() {
    let addresses = [
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "fc00::1",
        "fd12:3456::1",
        "fec0::1",
    ];
    assert_blocked(&addresses, BlockReason::Private);
}

#[test]
fn check_link_local_and_metadata_are_refused() {
    assert_blocked(&["169.254.169.254", "169.254.0.1", "fe80::1"], BlockReason::LinkLocal);
}

#[test]
fn check_shared_nat_is_refused() {
    assert_blocked(&["100.64.0.1", "100.127.255.254"], BlockReason::SharedNat);
}

#[test]
fn check_unspecified_is_refused() {
    assert_blocked(&["0.0.0.0", "0.1.2.3", "::"], BlockReason::Unspecified);
}

#[test]
fn check_multicast_and_broadcast_are_refused() {
    assert_blocked(&["224.0.0.1", "239.255.255.250", "ff02::1"], BlockReason::Multicast);
    assert_blocked(&["255.255.255.255"], BlockReason::Broadcast);
}

#[test]
fn check_reserved_ranges_are_refused() {
    let addresses =
        ["240.0.0.1", "254.255.255.254", "192.0.0.2", "192.0.0.170", "::ffff:240.0.0.1"];
    assert_blocked(&addresses, BlockReason::Reserved);
}

#[test]
fn check_ipv6_forms_of_blocked_ipv4_are_refused() {
    // IPv4-mapped, IPv4-compatible and NAT64 forms each stand for the IPv4 address inside.
    assert_blocked(&["::ffff:127.0.0.1", "::127.0.0.1"], BlockReason::Loopback);
    assert_blocked(&["::ffff:169.254.169.254", "64:ff9b::a9fe:a9fe"], BlockReason::LinkLocal);
    assert_blocked(&["::ffff:10.0.0.1", "::ffff:192.168.0.1"], BlockReason::Private);
    assert_blocked(&["::ffff:100.64.0.1"], BlockReason::SharedNat);
}

/// Asserts the strict guard passes each address.
fn assert_allowed(addresses: &[&str]) {
    for address in addresses {
        assert_eq!(NetworkGuard::STRICT.check(ip(address)), Ok(()), "{address}");
    }
}

#[test]
fn check_6to4_carrying_a_blocked_address_is_refused() {
    // 2002:V4ADDR::/48 (RFC 3056 section 2): the IPv4 address follows the first 16 bits.
    assert_blocked(&["2002:a00:1::1"], BlockReason::Private);
    assert_blocked(&["2002:7f00:1::"], BlockReason::Loopback);
    assert_blocked(&["2002:a9fe:a9fe::1"], BlockReason::LinkLocal);
}

#[test]
fn check_6to4_carrying_a_public_address_passes() {
    // 2002:c001:203:: is RFC 3056's own example, for 192.1.2.3.
    assert_allowed(&["2002:5db8:d70e::1", "2002:c001:203::"]);
}

#[test]
fn check_teredo_carrying_a_blocked_client_is_refused() {
    // 2001::/32 (RFC 4380 section 4): the last 32 bits are the client's address with every bit
    // inverted, here 10.0.0.1, 169.254.169.254 and 127.0.0.1. The server is 65.54.227.120.
    assert_blocked(&["2001:0:4136:e378:8000:63bf:f5ff:fffe"], BlockReason::Private);
    assert_blocked(&["2001:0:4136:e378:8000:63bf:5601:5601"], BlockReason::LinkLocal);
    assert_blocked(&["2001:0:4136:e378:8000:63bf:80ff:fffe"], BlockReason::Loopback);
}

#[test]
fn check_teredo_carrying_a_public_client_passes() {
    // The client is 93.184.215.14, inverted.
    assert_allowed(&["2001:0:4136:e378:8000:63bf:a247:28f1"]);
}

#[test]
fn check_ipv4_translated_carrying_a_blocked_address_is_refused() {
    // SIIT's ::ffff:0:0:0/96 (RFC 2765 section 2.1): the last 32 bits are the IPv4 address.
    assert_blocked(&["::ffff:0:a00:1"], BlockReason::Private);
    assert_blocked(&["::ffff:0:a9fe:a9fe"], BlockReason::LinkLocal);
    assert_blocked(&["::ffff:0:7f00:1"], BlockReason::Loopback);
}

#[test]
fn check_ipv4_translated_carrying_a_public_address_passes() {
    assert_allowed(&["::ffff:0:5db8:d70e"]);
}

#[test]
fn check_local_use_translation_prefix_is_refused_whatever_it_carries() {
    // 64:ff9b:1::/48 (RFC 8215) leads to the local network's own translator, and section 5
    // leaves where an IPv4 address sits inside it to that translator, so no decoding can be
    // trusted. Here 10.0.0.1, then 93.184.215.14 under one of the RFC's example prefixes.
    assert_blocked(&["64:ff9b:1::a00:1", "64:ff9b:1:fffe::5db8:d70e"], BlockReason::Private);
}

#[test]
fn check_public_addresses_pass() {
    let addresses = [
        "93.184.215.14",
        "192.0.1.1",
        "100.63.255.255",
        "100.128.0.1",
        "172.32.0.1",
        "2606:2800:21f:cb07:6820:80da:af6b:8b2c",
        "::ffff:93.184.215.14",
        "64:ff9b::5db8:d70e",
    ];
    assert_allowed(&addresses);
}

#[test]
fn check_allowing_loopback_passes_loopback_only() {
    let guard = NetworkGuard::allowing_loopback();
    assert_eq!(guard.check(ip("127.0.0.1")), Ok(()));
    assert_eq!(guard.check(ip("::1")), Ok(()));
    assert_eq!(guard.check(ip("10.0.0.1")), Err(BlockReason::Private));
    assert_eq!(guard.check(ip("169.254.169.254")), Err(BlockReason::LinkLocal));
}

#[test]
fn check_url_host_blocked_literal_is_refused() {
    let url = Url::parse("http://[::ffff:a9fe:a9fe]/latest/meta-data/").unwrap();
    let error = check_url_host(NetworkGuard::STRICT, &url).unwrap_err();
    let FetchError::Blocked { address, reason, .. } = error else {
        panic!("expected a blocked address, got {error:?}");
    };
    assert_eq!(address, ip("::ffff:169.254.169.254"));
    assert_eq!(reason, BlockReason::LinkLocal);
}

#[test]
fn check_url_host_name_is_left_to_the_resolver() {
    let url = Url::parse("https://example.com/").unwrap();
    assert_eq!(check_url_host(NetworkGuard::STRICT, &url), Ok(()));
}

#[tokio::test]
async fn look_up_name_of_a_loopback_address_is_refused() {
    // `localhost` resolves from the hosts file, never the network.
    let error = look_up(NetworkGuard::STRICT, "localhost").await.unwrap_err();
    assert!(
        matches!(error, FetchError::Blocked { reason: BlockReason::Loopback, .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn look_up_name_that_does_not_resolve_is_not_found() {
    // No system resolver takes a name with a NUL byte, so this fails without the network.
    let error = look_up(NetworkGuard::STRICT, "no\0such").await.unwrap_err();
    let FetchError::NotFound { host, detail } = &error else {
        panic!("expected a name not found, got {error:?}");
    };
    assert_eq!(host, "no\0such");
    assert_ne!(detail, "");
}

#[tokio::test]
async fn look_up_allowed_name_returns_its_addresses() {
    let addresses = look_up(NetworkGuard::allowing_loopback(), "localhost").await.unwrap();
    assert!(addresses.iter().any(|a| a.ip() == ip("127.0.0.1")), "{addresses:?}");
    assert!(addresses.iter().all(|a| a.ip().is_loopback()), "{addresses:?}");
}
