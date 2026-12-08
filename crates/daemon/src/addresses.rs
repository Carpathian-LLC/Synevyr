//! Addresses people give the daemon, such as an integration's URL.

#[cfg(test)]
mod tests;

use std::net::IpAddr;

use reqwest::Url;

/// The one host name that always means this machine.
const LOCALHOST: &str = "localhost";

/// Whether `url` names this machine, where plain HTTP never leaves the computer: `localhost`
/// or a loopback address.
#[must_use]
pub fn is_this_machine(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case(LOCALHOST) || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}
