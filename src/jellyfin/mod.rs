//! What a Jellyfin server knows, in the application's own words. Nothing else
//! speaks to the server, nor reads its vocabulary.

mod answers;
mod find;
mod library;
mod pictures;
mod sign_in;

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use ureq::http::header::AUTHORIZATION;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, http::Response};

pub use find::{Found, find};
pub use sign_in::{Code, Session, Viewer};

/// A server on the other side of the room answers well before.
const CONNECT_WITHIN: Duration = Duration::from_secs(5);
/// The whole library of a slow machine.
const ANSWER_WITHIN: Duration = Duration::from_secs(60);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// It is off, or on another network.
    #[error("the server cannot be reached: {0}")]
    Unreachable(#[source] ureq::Error),
    /// The password is wrong, or the viewer was signed out.
    #[error("the server does not let this viewer in")]
    Refused,
    #[error("there is no Jellyfin server at this address")]
    NotJellyfin,
    #[error("the server failed: {0}")]
    Failed(#[source] ureq::Error),
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(401) => Self::Refused,
            ureq::Error::StatusCode(_) | ureq::Error::Json(_) => Self::Failed(error),
            _ => Self::Unreachable(error),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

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
                    .root_certs(RootCerts::PlatformVerifier)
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
        let answer = self
            .agent
            .get(self.url(path))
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
    // A library of thousands of titles is larger than ureq's own limit.
    Ok(answer
        .body_mut()
        .with_config()
        .limit(u64::MAX)
        .read_json()?)
}
