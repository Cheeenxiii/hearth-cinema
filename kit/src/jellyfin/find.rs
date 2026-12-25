//! Finds the servers of the local network, and the one at an address.

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

use serde::Deserialize;
use ureq::ResponseExt;

use super::{Application, Error, Result, Server};
use crate::address::{addresses, first};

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
const FRONT_PAGES: [&str; 2] = ["web/", "api-docs/swagger/index.html"];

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
            Err(Error::AnotherServer)
        } else if self.startup_wizard_completed {
            Ok(())
        } else {
            Err(Error::Starting)
        }
    }
}

impl Server {
    /// The server at an address as someone types it, `192.168.1.5` or
    /// `media.example.org`.
    pub fn at(application: Application, typed: &str, device: &str) -> Result<Self> {
        first(
            addresses(typed, USUAL_PORT)
                .iter()
                .map(|address| Self::new(application, address, device).identify()),
        )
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
            let server = Self::new(self.application, address, &self.device);
            let info: PublicInfo = server.get(PUBLIC_INFO, &[], None)?;
            return info.check().map(|()| server);
        }
        super::read::<PublicInfo>(answer)?.check()?;
        let address = address
            .strip_suffix(PUBLIC_INFO)
            .ok_or(Error::AnotherServer)?;
        Ok(Self::new(self.application, address, &self.device))
    }
}
