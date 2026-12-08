//! Which addresses a fetch may connect to, and the resolver that holds every connection to that
//! answer.
//!
//! A page a model asks for must never reach this machine or the networks behind it, such as a
//! router's admin page or the cloud metadata service at `169.254.169.254`. Names are checked
//! when they resolve, inside the HTTP client's own resolver, so the connector only ever sees
//! addresses that passed and no second lookup can swap in another (DNS rebinding). Hosts
//! written as IP addresses never reach a resolver, so [`check_url_host`] checks them before
//! each request.

#[cfg(test)]
mod tests;

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use super::FetchError;

/// The NAT64 well-known prefix `64:ff9b::/96` (RFC 6052): the last 32 bits are an IPv4
/// address a NAT64 gateway connects to for this host.
const NAT64_PREFIX: [u16; 6] = [0x64, 0xff9b, 0, 0, 0, 0];
/// SIIT's IPv4-translated prefix `::ffff:0:0:0/96` (RFC 2765 section 2.1): the last 32 bits
/// are an IPv4 address.
const IPV4_TRANSLATED_PREFIX: [u16; 6] = [0, 0, 0, 0, 0xffff, 0];
/// The Teredo prefix `2001::/32` (RFC 4380 section 2.6): the last 32 bits are the client's
/// IPv4 address with every bit inverted (section 4).
const TEREDO_PREFIX: [u16; 2] = [0x2001, 0];
/// The 6to4 prefix `2002::/16` (RFC 3056 section 2): the next 32 bits are the site's IPv4
/// address.
const SIX_TO_FOUR_PREFIX: [u16; 1] = [0x2002];
/// The local-use translation prefix `64:ff9b:1::/48` (RFC 8215), which leads to the local
/// network's own translator. Section 5 leaves where an IPv4 address sits inside it to that
/// translator, so no decoding can be trusted and the whole prefix is refused.
const LOCAL_TRANSLATION_PREFIX: [u16; 3] = [0x64, 0xff9b, 1];
/// The mask and value of the deprecated IPv6 site-local range `fec0::/10` (RFC 3879), which
/// some networks still route privately.
const SITE_LOCAL_MASK: u16 = 0xffc0;
const SITE_LOCAL_PREFIX: u16 = 0xfec0;
/// The first octet of `240.0.0.0/4`, reserved for future use (RFC 1112), which some cloud
/// networks use for private subnets.
const RESERVED_FIRST_OCTET: u8 = 240;
/// The first three octets of `192.0.0.0/24`, the IETF's protocol assignments (RFC 6890), where
/// a DS-Lite home router has its tunnel address (RFC 6333).
const IETF_BLOCK: [u8; 3] = [192, 0, 0];

/// Why an address is off limits to a fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockReason {
    /// `127.0.0.0/8` or `::1`: this machine.
    Loopback,
    /// RFC 1918 (`10/8`, `172.16/12`, `192.168/16`), unique local `fc00::/7`, site-local
    /// `fec0::/10`, or the local-use translation prefix `64:ff9b:1::/48` (RFC 8215): a private
    /// network.
    Private,
    /// `169.254.0.0/16` or `fe80::/10`, which includes the cloud metadata service.
    LinkLocal,
    /// `100.64.0.0/10` (RFC 6598), the shared space carriers use for NAT.
    SharedNat,
    /// `0.0.0.0/8` or `::`, which some systems send to this machine.
    Unspecified,
    /// `224.0.0.0/4` or `ff00::/8`.
    Multicast,
    /// `255.255.255.255`.
    Broadcast,
    /// `240.0.0.0/4`, reserved for future use, or the IETF's `192.0.0.0/24` (RFC 6890): never
    /// public, and used privately by some networks.
    Reserved,
}

impl fmt::Display for BlockReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Loopback => "a loopback address on this machine",
            Self::Private => "a private network address",
            Self::LinkLocal => "a link-local address, where cloud metadata services live",
            Self::SharedNat => "a carrier-grade NAT address",
            Self::Unspecified => "an unspecified address, which some systems send to this machine",
            Self::Multicast => "a multicast address",
            Self::Broadcast => "the broadcast address",
            Self::Reserved => "a reserved address that some networks use privately",
        })
    }
}

/// Decides which addresses a fetch may connect to. Production code uses [`Self::STRICT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkGuard {
    allows_loopback: bool,
}

impl NetworkGuard {
    /// Refuses every address class [`BlockReason`] names, in IPv4, IPv6 and every IPv6 form
    /// that stands for an IPv4 address.
    pub const STRICT: Self = Self { allows_loopback: false };

    /// The strict guard with loopback allowed, so a test can reach a server on this machine.
    #[cfg(test)]
    pub(crate) const fn allowing_loopback() -> Self {
        Self { allows_loopback: true }
    }

    /// Whether a fetch may connect to `address`.
    ///
    /// # Errors
    ///
    /// Fails with the reason the address is off limits.
    pub fn check(self, address: IpAddr) -> Result<(), BlockReason> {
        match classify(address) {
            None => Ok(()),
            Some(BlockReason::Loopback) if self.allows_loopback => Ok(()),
            Some(reason) => Err(reason),
        }
    }
}

/// Refuses `url` when its host is an IP address the guard blocks. A name passes here and is
/// checked when the client resolves it.
pub(super) fn check_url_host(guard: NetworkGuard, url: &Url) -> Result<(), FetchError> {
    let Some(host) = url.host_str() else {
        let reason = "it names no host".to_owned();
        return Err(FetchError::InvalidUrl { url: url.to_string(), reason });
    };
    // The URL keeps IPv6 hosts in brackets.
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    match bare.parse::<IpAddr>() {
        Ok(address) => check_address(guard, host, address),
        Err(_) => Ok(()),
    }
}

fn check_address(guard: NetworkGuard, host: &str, address: IpAddr) -> Result<(), FetchError> {
    guard.check(address).map_err(|reason| FetchError::Blocked {
        host: host.to_owned(),
        address,
        reason,
    })
}

/// The web client's resolver: it looks each name up once and hands the connector only
/// addresses the guard passed. One blocked address refuses the whole name, since a name that
/// mixes public and private addresses is how a rebinding attack starts.
pub(super) struct GuardedResolver {
    guard: NetworkGuard,
}

impl GuardedResolver {
    pub(super) const fn new(guard: NetworkGuard) -> Self {
        Self { guard }
    }
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let guard = self.guard;
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addresses = look_up(guard, &host).await?;
            let addrs: Addrs = Box::new(addresses.into_iter());
            Ok(addrs)
        })
    }
}

async fn look_up(guard: NetworkGuard, host: &str) -> Result<Vec<SocketAddr>, FetchError> {
    let not_found = |detail: String| FetchError::NotFound { host: host.to_owned(), detail };
    // Port 0 tells the connector to use the URL's port or the scheme's default.
    let addresses: Vec<SocketAddr> =
        tokio::net::lookup_host((host, 0)).await.map_err(|e| not_found(e.to_string()))?.collect();
    if addresses.is_empty() {
        return Err(not_found("it has no addresses".to_owned()));
    }
    for address in &addresses {
        check_address(guard, host, address.ip())?;
    }
    Ok(addresses)
}

fn classify(address: IpAddr) -> Option<BlockReason> {
    match address {
        IpAddr::V4(v4) => classify_v4(v4),
        IpAddr::V6(v6) => classify_v6(v6),
    }
}

fn classify_v4(address: Ipv4Addr) -> Option<BlockReason> {
    let [first, second, third, _] = address.octets();
    let reason = if address.is_loopback() {
        BlockReason::Loopback
    } else if address.is_private() {
        BlockReason::Private
    } else if address.is_link_local() {
        BlockReason::LinkLocal
    } else if is_shared_nat(first, second) {
        BlockReason::SharedNat
    } else if first == 0 {
        BlockReason::Unspecified
    } else if address.is_multicast() {
        BlockReason::Multicast
    } else if address.is_broadcast() {
        BlockReason::Broadcast
    } else if first >= RESERVED_FIRST_OCTET || [first, second, third] == IETF_BLOCK {
        BlockReason::Reserved
    } else {
        return None;
    };
    Some(reason)
}

/// Whether an address starting `first.second` is in `100.64.0.0/10`.
fn is_shared_nat(first: u8, second: u8) -> bool {
    first == 100 && (64..=127).contains(&second)
}

fn classify_v6(address: Ipv6Addr) -> Option<BlockReason> {
    if address.is_loopback() {
        return Some(BlockReason::Loopback);
    }
    if address.is_unspecified() {
        return Some(BlockReason::Unspecified);
    }
    if let Some(v4) = embedded_v4(address) {
        return classify_v4(v4);
    }
    let segments = address.segments();
    let [first, ..] = segments;
    let reason = if address.is_unique_local()
        || first & SITE_LOCAL_MASK == SITE_LOCAL_PREFIX
        || segments.starts_with(&LOCAL_TRANSLATION_PREFIX)
    {
        BlockReason::Private
    } else if address.is_unicast_link_local() {
        BlockReason::LinkLocal
    } else if address.is_multicast() {
        BlockReason::Multicast
    } else {
        return None;
    };
    Some(reason)
}

/// The IPv4 address an IPv6 one stands for: IPv4-mapped `::ffff:0:0/96`, the deprecated
/// IPv4-compatible `::/96`, NAT64 `64:ff9b::/96`, SIIT's IPv4-translated `::ffff:0:0:0/96`,
/// Teredo `2001::/32` or 6to4 `2002::/16`.
fn embedded_v4(address: Ipv6Addr) -> Option<Ipv4Addr> {
    if let Some(v4) = address.to_ipv4() {
        return Some(v4);
    }
    let segments = address.segments();
    let [_, site_high, site_low, .., high, low] = segments;
    let last = v4_from_segments(high, low);
    if segments.starts_with(&NAT64_PREFIX) || segments.starts_with(&IPV4_TRANSLATED_PREFIX) {
        Some(last)
    } else if segments.starts_with(&TEREDO_PREFIX) {
        Some(Ipv4Addr::from(!u32::from(last)))
    } else if segments.starts_with(&SIX_TO_FOUR_PREFIX) {
        Some(v4_from_segments(site_high, site_low))
    } else {
        None
    }
}

/// The IPv4 address two IPv6 segments hold, the high half first.
fn v4_from_segments(high: u16, low: u16) -> Ipv4Addr {
    Ipv4Addr::from((u32::from(high) << u16::BITS) | u32::from(low))
}
