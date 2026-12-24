//! A Jellyfin server: finding it, signing in, and asking it things. What an
//! application reads there, and the words for it, are its own.

mod account;
mod find;
mod sign_in;

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use ureq::Agent;
use ureq::http::header::AUTHORIZATION;

use crate::http::{self, ANSWER_WITHIN, read};
pub use crate::http::{Error, Result};
pub use account::Account;
pub use find::{Found, find};
pub use sign_in::{Code, ListedAccount, Session, Trial};

/// How an application presents itself to the server.
#[derive(Debug, Clone, Copy)]
pub struct Application {
    pub name: &'static str,
    pub version: &'static str,
}

/// A server, whoever is signed in. Its calls block.
#[derive(Debug, Clone)]
pub struct Server {
    application: Application,
    agent: Agent,
    /// Without a slash at its end.
    address: String,
    device: Arc<str>,
}

impl Server {
    /// `device` names this installation, and stays the same from one run to the
    /// next: the server ties those who signed in to it.
    pub fn new(application: Application, address: &str, device: &str) -> Self {
        Self {
            application,
            agent: http::agent(),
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

    /// Reads what is at a path, for the one who is signed in or for anyone.
    pub fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
        session: Option<&Session>,
    ) -> Result<T> {
        self.get_within(ANSWER_WITHIN, path, query, session)
    }

    /// As [`Self::get`], for an answer that is not worth a longer wait.
    pub fn get_within<T: DeserializeOwned>(
        &self,
        limit: Duration,
        path: &str,
        query: &[(&str, &str)],
        session: Option<&Session>,
    ) -> Result<T> {
        let answer = self
            .agent
            .get(self.url(path))
            .config()
            .timeout_global(Some(limit))
            .build()
            .query_pairs(query.iter().copied())
            .header(AUTHORIZATION, self.authorization(session))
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

    /// Makes the requests that [`Self::get`] does not: they go to an [`Self::url`],
    /// and tell who asks with an [`Self::authorization`].
    pub fn agent(&self) -> &Agent {
        &self.agent
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}/{path}", self.address)
    }

    /// The header of that name.
    pub fn authorization(&self, session: Option<&Session>) -> String {
        let mut authorization = format!(
            r#"MediaBrowser Client="{}", Device="Hearth", DeviceId="{}", Version="{}""#,
            self.application.name, self.device, self.application.version
        );
        if let Some(session) = session {
            authorization.push_str(&format!(r#", Token="{}""#, session.token));
        }
        authorization
    }
}
