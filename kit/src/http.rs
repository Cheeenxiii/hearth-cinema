//! Asking a server things over HTTP, whichever kind it is.

use std::io;
use std::time::Duration;

use serde::de::DeserializeOwned;
use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::typestate::AgentScope;
use ureq::{Agent, Body, http::Response};

/// A server on the other side of the room answers well before.
const CONNECT_WITHIN: Duration = Duration::from_secs(5);
/// A page of the library, from a slow machine.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(60);
/// Larger than any page of the library, in bytes.
pub const LARGEST_ANSWER: u64 = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// It is off, or on another network.
    #[error("the server cannot be reached: {0}")]
    Unreachable(#[source] ureq::Error),
    /// The password is wrong, or the viewer was signed out.
    #[error("the server does not let this viewer in")]
    Refused,
    /// The account is closed, for now or for good, or not open to this device.
    #[error("the server has closed this account")]
    Forbidden,
    /// Its certificate is not one that the system accepts.
    #[error("the server cannot be trusted: {0}")]
    Untrusted(#[source] ureq::Error),
    /// It takes a while, above all after an update: what stands before it on the
    /// network may then answer in its place. A server that nobody has set up yet
    /// stays so.
    #[error("the server is not ready yet")]
    Starting,
    #[error("there is another server at this address, or something else")]
    AnotherServer,
    #[error("the server does not have what it was asked for")]
    Missing,
    #[error("the server failed: {0}")]
    Failed(#[source] ureq::Error),
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(401) => Self::Refused,
            ureq::Error::StatusCode(403) => Self::Forbidden,
            ureq::Error::StatusCode(404) => Self::Missing,
            ureq::Error::StatusCode(502..=504) => Self::Starting,
            ureq::Error::Io(ref refused) if refuses_certificate(refused) => Self::Untrusted(error),
            // A compressed answer was cut short.
            ureq::Error::Decompress(_, ref cut) if cut.kind() == io::ErrorKind::UnexpectedEof => {
                Self::Unreachable(error)
            }
            ureq::Error::Io(_)
            | ureq::Error::Timeout(_)
            | ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed => Self::Unreachable(error),
            _ => Self::Failed(error),
        }
    }
}

impl Error {
    /// Whether the server gives nothing at all for now.
    pub fn is_absence(&self) -> bool {
        matches!(self, Self::Unreachable(_) | Self::Starting)
    }
}

fn refuses_certificate(error: &io::Error) -> bool {
    error
        .get_ref()
        .and_then(|error| error.downcast_ref())
        .is_some_and(|error| matches!(error, rustls::Error::InvalidCertificate(_)))
}

pub type Result<T> = std::result::Result<T, Error>;

/// The certificate authorities that this system trusts.
#[cfg(not(target_os = "android"))]
fn authorities() -> RootCerts {
    RootCerts::PlatformVerifier
}

/// The certificate authorities that this system trusts, which the activity
/// writes down as it starts.
#[cfg(target_os = "android")]
fn authorities() -> RootCerts {
    use std::fs;
    use ureq::tls::{PemItem, parse_pem};

    let written = openssl_probe::probe().cert_file.and_then(|file| {
        fs::read(file)
            .inspect_err(|error| tracing::warn!(%error, "no server can be trusted"))
            .ok()
    });
    let written = written.unwrap_or_default();
    parse_pem(&written)
        .filter_map(|item| match item {
            Ok(PemItem::Certificate(certificate)) => Some(certificate),
            _ => None,
        })
        .collect::<Vec<_>>()
        .into()
}

/// As many as ask at once for the pictures of a page: to connect again takes
/// longer than most of them.
const CONNECTIONS: usize = 8;

/// How a server is asked: it is given up when it is silent, and trusted when the
/// system does.
pub fn config() -> ConfigBuilder<AgentScope> {
    Agent::config_builder()
        .timeout_connect(Some(CONNECT_WITHIN))
        .timeout_global(Some(ANSWER_WITHIN))
        .max_idle_connections_per_host(CONNECTIONS)
        // A server at home may have a certificate of its owner's own.
        .tls_config(TlsConfig::builder().root_certs(authorities()).build())
}

pub fn agent() -> Agent {
    config().build().into()
}

/// What an answer holds.
pub fn read<T: DeserializeOwned>(answer: Response<Body>) -> Result<T> {
    Ok(serde_json::from_slice(&read_whole(answer)?).map_err(ureq::Error::Json)?)
}

/// The same, as it is.
pub fn read_whole(mut answer: Response<Body>) -> Result<Vec<u8>> {
    Ok(answer
        .body_mut()
        .with_config()
        .limit(LARGEST_ANSWER)
        .read_to_vec()?)
}
