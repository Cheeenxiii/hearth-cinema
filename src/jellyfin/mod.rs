//! What a Jellyfin server knows, in the application's own words. Nothing else
//! speaks to the server, nor reads its vocabulary.

mod answers;
mod channels;
mod copying;
mod find;
mod library;
mod people;
mod pictures;
mod playing;
mod sheets;
mod sign_in;
mod viewer;

use std::io;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use ureq::http::header::AUTHORIZATION;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, http::Response};

pub use channels::OpenChannel;
pub use copying::Part;
pub use find::{Found, find};
pub use people::TITLES_PER_REQUEST;
pub use playing::Moment;
pub use sign_in::{Account, Code, Session, Trial};

/// A server on the other side of the room answers well before.
const CONNECT_WITHIN: Duration = Duration::from_secs(5);
/// A page of the library, from a slow machine.
const ANSWER_WITHIN: Duration = Duration::from_secs(60);
/// Larger than any page of the library, in bytes.
const LARGEST_ANSWER: u64 = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// It is off, or on another network.
    #[error("the server cannot be reached: {0}")]
    Unreachable(#[source] ureq::Error),
    /// The password is wrong, or the viewer was signed out.
    #[error("the server does not let this viewer in")]
    Refused,
    /// The account is closed, for now or for good, or not open to this console.
    #[error("the server has closed this account")]
    Forbidden,
    /// Its certificate is not one that the system accepts.
    #[error("the server cannot be trusted: {0}")]
    Untrusted(#[source] ureq::Error),
    /// It takes a while, above all after an update. A server that nobody has
    /// set up yet stays so.
    #[error("the server is not ready yet")]
    Starting,
    #[error("there is no Jellyfin server at this address")]
    NotJellyfin,
    #[error("the server has nothing to play")]
    Unplayable,
    #[error("the server failed: {0}")]
    Failed(#[source] ureq::Error),
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(401) => Self::Refused,
            ureq::Error::StatusCode(403) => Self::Forbidden,
            ureq::Error::StatusCode(503) => Self::Starting,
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

/// A server, before anyone signs in. Its calls block.
#[derive(Debug, Clone)]
pub struct Server {
    agent: Agent,
    /// Without a slash at its end.
    address: String,
    device: Arc<str>,
}

impl Server {
    /// `device` names this installation, and stays the same from one run to the
    /// next: the server ties the viewers signed in to it.
    pub fn new(address: &str, device: &str) -> Self {
        let agent = Agent::config_builder()
            .timeout_connect(Some(CONNECT_WITHIN))
            .timeout_global(Some(ANSWER_WITHIN))
            // A server at home may have a certificate of its owner's own.
            .tls_config(
                TlsConfig::builder()
                    .root_certs(authorities())
                    .build(),
            )
            .build()
            .into();
        Self {
            agent,
            address: address.trim_end_matches('/').to_owned(),
            device: device.into(),
        }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
        token: Option<&str>,
    ) -> Result<T> {
        self.get_within(ANSWER_WITHIN, path, query, token)
    }

    fn get_within<T: DeserializeOwned>(
        &self,
        limit: Duration,
        path: &str,
        query: &[(&str, &str)],
        token: Option<&str>,
    ) -> Result<T> {
        let answer = self
            .agent
            .get(self.url(path))
            .config()
            .timeout_global(Some(limit))
            .build()
            .query_pairs(query.iter().copied())
            .header(AUTHORIZATION, self.authorization(token))
            .call()?;
        read(answer)
    }

    fn post<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T> {
        let answer = self
            .agent
            .post(self.url(path))
            .header(AUTHORIZATION, self.authorization(None))
            .send_json(body)?;
        read(answer)
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{path}", self.address)
    }

    fn authorization(&self, token: Option<&str>) -> String {
        let mut authorization = format!(
            r#"MediaBrowser Client="Hearth Cinema", Device="Hearth", DeviceId="{}", Version="{}""#,
            self.device,
            env!("CARGO_PKG_VERSION")
        );
        if let Some(token) = token {
            authorization.push_str(&format!(r#", Token="{token}""#));
        }
        authorization
    }
}

fn read<T: DeserializeOwned>(mut answer: Response<Body>) -> Result<T> {
    let body = answer
        .body_mut()
        .with_config()
        .limit(LARGEST_ANSWER)
        .read_to_vec()?;
    Ok(serde_json::from_slice(&body).map_err(ureq::Error::Json)?)
}
