//! Which ports a fetch may send to.
//!
//! A service other than the web, such as a mail server on port 25, can read the lines of an
//! HTTP request as its own commands and act on them. Browsers refuse the ports such services
//! use, and a fetch refuses the same ones: the WHATWG Fetch standard's bad ports.

#[cfg(test)]
mod tests;

use std::fmt;

use reqwest::Url;

use super::FetchError;

/// The Fetch standard's bad ports, each with the service the standard names for it, copied
/// from the table at <https://fetch.spec.whatwg.org/#port-blocking>. The standard names no
/// service for 0, 77 and 87.
const BAD_PORTS: &[(u16, Option<&str>)] = &[
    (0, None),
    (1, Some("tcpmux")),
    (7, Some("echo")),
    (9, Some("discard")),
    (11, Some("systat")),
    (13, Some("daytime")),
    (15, Some("netstat")),
    (17, Some("qotd")),
    (19, Some("chargen")),
    (20, Some("ftp-data")),
    (21, Some("ftp")),
    (22, Some("ssh")),
    (23, Some("telnet")),
    (25, Some("smtp")),
    (37, Some("time")),
    (42, Some("name")),
    (43, Some("nicname")),
    (53, Some("domain")),
    (69, Some("tftp")),
    (77, None),
    (79, Some("finger")),
    (87, None),
    (95, Some("supdup")),
    (101, Some("hostname")),
    (102, Some("iso-tsap")),
    (103, Some("gppitnp")),
    (104, Some("acr-nema")),
    (109, Some("pop2")),
    (110, Some("pop3")),
    (111, Some("sunrpc")),
    (113, Some("auth")),
    (115, Some("sftp")),
    (117, Some("uucp-path")),
    (119, Some("nntp")),
    (123, Some("ntp")),
    (135, Some("epmap")),
    (137, Some("netbios-ns")),
    (139, Some("netbios-ssn")),
    (143, Some("imap")),
    (161, Some("snmp")),
    (179, Some("bgp")),
    (389, Some("ldap")),
    (427, Some("svrloc")),
    (465, Some("submissions")),
    (512, Some("exec")),
    (513, Some("login")),
    (514, Some("shell")),
    (515, Some("printer")),
    (526, Some("tempo")),
    (530, Some("courier")),
    (531, Some("chat")),
    (532, Some("netnews")),
    (540, Some("uucp")),
    (548, Some("afp")),
    (554, Some("rtsp")),
    (556, Some("remotefs")),
    (563, Some("nntps")),
    (587, Some("submission")),
    (601, Some("syslog-conn")),
    (636, Some("ldaps")),
    (989, Some("ftps-data")),
    (990, Some("ftps")),
    (993, Some("imaps")),
    (995, Some("pop3s")),
    (1719, Some("h323gatestat")),
    (1720, Some("h323hostcall")),
    (1723, Some("pptp")),
    (2049, Some("nfs")),
    (3659, Some("apple-sasl")),
    (4045, Some("npp")),
    (4190, Some("sieve")),
    (5060, Some("sip")),
    (5061, Some("sips")),
    (6000, Some("x11")),
    (6566, Some("sane-port")),
    (6665, Some("ircu")),
    (6666, Some("ircu")),
    (6667, Some("ircu")),
    (6668, Some("ircu")),
    (6669, Some("ircu")),
    (6679, Some("osaut")),
    (6697, Some("ircs-u")),
    (10080, Some("amanda")),
];

/// A port a fetch refuses: one of the Fetch standard's bad ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadPort {
    /// The port number.
    pub number: u16,
    /// The service the standard names for the port, such as `smtp` for 25.
    pub service: Option<&'static str>,
}

impl fmt::Display for BadPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.service {
            Some(service) => write!(f, "port {} ({service})", self.number),
            None => write!(f, "port {}", self.number),
        }
    }
}

/// Refuses `url` when it names a bad port. A URL that names no port goes to its scheme's
/// default, 80 or 443, which is never one.
pub(super) fn check_url_port(url: &Url) -> Result<(), FetchError> {
    let Some(number) = url.port() else {
        return Ok(());
    };
    match BAD_PORTS.iter().find(|&&(bad, _)| bad == number) {
        Some(&(number, service)) => Err(FetchError::BlockedPort {
            host: url.host_str().unwrap_or_default().to_owned(),
            port: BadPort { number, service },
        }),
        None => Ok(()),
    }
}
