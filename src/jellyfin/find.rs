//! Finds the servers of the local network, and the one at an address.

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, UdpSocket};
use std::time::{Duration, Instant};

use serde::Deserialize;
use ureq::ResponseExt;

use super::{Error, Result, Server};

const PORT: u16 = 7359;
const QUESTION: &[u8] = b"Who is JellyfinServer?";

/// The port of a server that was given none.
const USUAL_PORT: u16 = 8096;

/// A server that answered.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Found {
    pub id: String,
    pub name: String,
    pub address: String,
}

/// The servers of the local network that answer within `patience`, by name.
pub fn find(patience: Duration) -> io::Result<Vec<Found>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.set_broadcast(true)?;
    socket.send_to(QUESTION, (Ipv4Addr::BROADCAST, PORT))?;
    let found = answers(&socket, patience)?;
    let mut found: Vec<_> = found.into_values().collect();
    found.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(found)
}

/// A server with several addresses answers once from each.
fn answers(socket: &UdpSocket, patience: Duration) -> io::Result<BTreeMap<String, Found>> {
    let until = Instant::now() + patience;
    let mut found = BTreeMap::new();
    let mut answer = [0; 2048];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(found);
        }
        socket.set_read_timeout(Some(left))?;
        match socket.recv(&mut answer) {
            Ok(length) => {
                if let Ok(server) = serde_json::from_slice::<Found>(&answer[..length]) {
                    found.entry(server.id.clone()).or_insert(server);
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return Ok(found);
            }
            Err(error) => return Err(error),
        }
    }
}

const PUBLIC_INFO: &str = "System/Info/Public";
/// Where a server sends those who ask for nothing it has: to its web page, or to
/// its manual when it is installed without one.
const FRONT_PAGES: [&str; 2] = ["web/", "api-docs/swagger"];

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PublicInfo {
    product_name: String,
    /// Also false at the end of each start, before the server knows its address.
    startup_wizard_completed: bool,
}

impl PublicInfo {
    fn check(self) -> Result<()> {
        if !self.product_name.starts_with("Jellyfin") {
            Err(Error::NotJellyfin)
        } else if self.startup_wizard_completed {
            Ok(())
        } else {
            Err(Error::Starting)
        }
    }
}

impl Server {
    /// The server at an address as a viewer types it, `192.168.1.5` or
    /// `films.example.org`.
    pub fn at(typed: &str, device: &str) -> Result<Self> {
        let mut error = None;
        for address in addresses(typed) {
            match Self::new(&address, device).identify() {
                Ok(server) => return Ok(server),
                Err(error @ (Error::Starting | Error::Untrusted(_))) => return Err(error),
                // An answer says more than silence.
                Err(Error::Unreachable(silence)) => {
                    error.get_or_insert(Error::Unreachable(silence));
                }
                Err(_) => error = Some(Error::NotJellyfin),
            }
        }
        Err(error.unwrap_or(Error::NotJellyfin))
    }

    /// This server, at the address that it sends to.
    fn identify(self) -> Result<Self> {
        let answer = self.agent.get(self.url(PUBLIC_INFO)).call()?;
        let address = answer.get_uri().to_string();
        // One that is not at the root of its address sends there to its front
        // page, whatever was asked for.
        let base = FRONT_PAGES
            .iter()
            .find_map(|page| address.strip_suffix(page));
        if let Some(address) = base {
            let server = Self::new(address, &self.device);
            let info: PublicInfo = server.get(PUBLIC_INFO, &[], None)?;
            return info.check().map(|()| server);
        }
        super::read::<PublicInfo>(answer)?.check()?;
        let address = address
            .strip_suffix(PUBLIC_INFO)
            .ok_or(Error::NotJellyfin)?;
        Ok(Self::new(address, &self.device))
    }
}

/// The addresses that a typed one can stand for, the likeliest first.
fn addresses(typed: &str) -> Vec<String> {
    let typed = typed.trim().trim_end_matches('/');
    if typed.contains("://") {
        return vec![typed.to_owned()];
    }
    let (host, path) = typed.split_at(typed.find('/').unwrap_or(typed.len()));
    let host = match host.parse::<Ipv6Addr>() {
        Ok(address) => format!("[{address}]"),
        Err(_) => host.to_owned(),
    };
    let plain = format!("http://{host}{path}");
    let secure = format!("https://{host}{path}");
    let has_port = host
        .rsplit_once(':')
        .is_some_and(|(_, port)| port.parse::<u16>().is_ok());
    if has_port {
        return vec![plain, secure];
    }
    let usual = format!("http://{host}:{USUAL_PORT}{path}");
    let is_name = host.contains('.') && host.parse::<Ipv4Addr>().is_err();
    if is_name {
        vec![secure, usual, plain]
    } else {
        vec![usual, secure, plain]
    }
}

#[cfg(test)]
mod tests {
    use super::addresses;

    #[test]
    fn a_typed_address_is_completed() {
        for (typed, expected) in [
            (
                "192.168.1.5",
                &[
                    "http://192.168.1.5:8096",
                    "https://192.168.1.5",
                    "http://192.168.1.5",
                ][..],
            ),
            (
                "films.example.org/tv/",
                &[
                    "https://films.example.org/tv",
                    "http://films.example.org:8096/tv",
                    "http://films.example.org/tv",
                ],
            ),
            ("nas:80", &["http://nas:80", "https://nas:80"]),
            (
                "fe80::1",
                &[
                    "http://[fe80::1]:8096",
                    "https://[fe80::1]",
                    "http://[fe80::1]",
                ],
            ),
            (
                "[fe80::1]:80",
                &["http://[fe80::1]:80", "https://[fe80::1]:80"],
            ),
            (
                " https://films.example.org ",
                &["https://films.example.org"],
            ),
        ] {
            assert_eq!(addresses(typed), expected, "{typed}");
        }
    }
}
