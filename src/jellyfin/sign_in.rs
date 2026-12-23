//! Signs a viewer in, with a code or a password.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Result, Server};

/// A viewer that the server lists before anyone signs in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Viewer {
    pub id: String,
    pub name: String,
    pub has_password: bool,
}

/// A viewer who is signed in, to be kept from one run to the next.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub viewer: String,
    pub(super) token: String,
}

/// A code to type on a device where the viewer is already signed in.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Code {
    pub code: String,
    secret: String,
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
}

impl From<SignedIn> for Session {
    fn from(signed_in: SignedIn) -> Self {
        Self {
            viewer: signed_in.user.id,
            token: signed_in.access_token,
        }
    }
}

impl Server {
    /// The viewers that the server does not hide.
    pub fn viewers(&self) -> Result<Vec<Viewer>> {
        self.get("Users/Public", &[], None)
    }

    pub fn sign_in(&self, name: &str, password: &str) -> Result<Session> {
        let signed_in: SignedIn = self.post(
            "Users/AuthenticateByName",
            &json!({ "Username": name, "Pw": password }),
        )?;
        Ok(signed_in.into())
    }

    /// Whether the server lets viewers sign in with a code.
    pub fn takes_codes(&self) -> Result<bool> {
        self.get("QuickConnect/Enabled", &[], None)
    }

    pub fn new_code(&self) -> Result<Code> {
        self.post("QuickConnect/Initiate", &json!({}))
    }

    /// Signs in the viewer who typed the code; `None` as long as nobody has.
    pub fn sign_in_with(&self, code: &Code) -> Result<Option<Session>> {
        let progress: Progress =
            self.get("QuickConnect/Connect", &[("secret", &code.secret)], None)?;
        if !progress.authenticated {
            return Ok(None);
        }
        let signed_in: SignedIn = self.post(
            "Users/AuthenticateWithQuickConnect",
            &json!({ "Secret": code.secret }),
        )?;
        Ok(Some(signed_in.into()))
    }
}
