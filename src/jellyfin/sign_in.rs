//! Signs a viewer in, with a code or a password.

use serde::{Deserialize, Serialize};
use serde_json::json;
use ureq::http::header::AUTHORIZATION;

use super::{Error, Result, Server};

/// Someone that the server lists before anyone signs in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Account {
    pub id: String,
    pub name: String,
}

/// A viewer who is signed in, to be kept from one run to the next.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub viewer: String,
    #[serde(default)]
    pub name: String,
    pub(super) token: String,
}

/// A code to type on a device where the viewer is already signed in.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Code {
    pub code: String,
    secret: String,
}

/// What came of a code.
pub enum Trial {
    /// Nobody has typed it yet.
    Waiting,
    /// It was not typed in time: another is needed.
    Expired,
    SignedIn(Session),
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Progress {
    authenticated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SignedIn {
    access_token: String,
    user: User,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct User {
    id: String,
    #[serde(default)]
    name: String,
}

impl From<SignedIn> for Session {
    fn from(signed_in: SignedIn) -> Self {
        Self {
            viewer: signed_in.user.id,
            name: signed_in.user.name,
            token: signed_in.access_token,
        }
    }
}

impl Server {
    /// The accounts that the server does not hide.
    pub fn accounts(&self) -> Result<Vec<Account>> {
        self.get("Users/Public", &[], None)
    }

    pub fn sign_in(&self, name: &str, password: &str) -> Result<Session> {
        let signed_in: SignedIn = self.post(
            "Users/AuthenticateByName",
            &json!({ "Username": name, "Pw": password }),
        )?;
        Ok(signed_in.into())
    }

    /// The server forgets the session.
    pub fn sign_out(&self, session: &Session) -> Result<()> {
        let authorization = self.authorization(Some(&session.token));
        self.agent
            .post(self.url("Sessions/Logout"))
            .header(AUTHORIZATION, authorization)
            .send_empty()?;
        Ok(())
    }

    /// Whether the server lets viewers sign in with a code.
    pub fn takes_codes(&self) -> Result<bool> {
        self.get("QuickConnect/Enabled", &[], None)
    }

    pub fn new_code(&self) -> Result<Code> {
        self.post("QuickConnect/Initiate", &json!({}))
    }

    /// Signs in the viewer who typed the code, once it is done.
    pub fn sign_in_with(&self, code: &Code) -> Result<Trial> {
        let progress: Progress =
            match self.get("QuickConnect/Connect", &[("secret", &code.secret)], None) {
                Err(Error::Failed(ureq::Error::StatusCode(404))) => return Ok(Trial::Expired),
                progress => progress?,
            };
        if !progress.authenticated {
            return Ok(Trial::Waiting);
        }
        let signed_in: SignedIn = self.post(
            "Users/AuthenticateWithQuickConnect",
            &json!({ "Secret": code.secret }),
        )?;
        Ok(Trial::SignedIn(signed_in.into()))
    }
}
