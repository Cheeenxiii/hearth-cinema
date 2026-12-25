//! A Jellyfin server that an application is linked to, and who is signed in
//! there.

use serde::{Deserialize, Serialize};

use super::{Application, Server, Session};

/// Kept from one run to the next.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    address: String,
    /// Names this installation to the server.
    device: String,
    pub session: Session,
}

impl Account {
    pub fn new(server: &Server, session: Session) -> Self {
        Self {
            address: server.address().to_owned(),
            device: server.device().to_owned(),
            session,
        }
    }

    pub fn server(&self, application: Application) -> Server {
        Server::new(application, &self.address, &self.device)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::files;

    const APPLICATION: Application = Application {
        name: "Test",
        version: "1",
    };

    #[test]
    fn an_account_is_found_again() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("new/account.json");
        assert!(files::read::<Account>(&file)?.is_none());

        let session: Session = serde_json::from_value(json!({ "viewer": "sam", "token": "key" }))?;
        let server = Server::new(APPLICATION, "http://nas:8096/", "device");
        files::keep(&file, &Account::new(&server, session.clone()))?;

        let account: Account = files::read(&file)?.ok_or("no account")?;
        assert!(account.session == session);
        assert_eq!(account.server(APPLICATION).address(), "http://nas:8096");
        assert_eq!(account.server(APPLICATION).device(), "device");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn an_account_is_hidden_from_other_users() -> Result<(), Box<dyn std::error::Error>> {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir()?;
        let file = directory.path().join("account.json");
        files::keep(&file, &json!({}))?;
        assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
        Ok(())
    }
}
