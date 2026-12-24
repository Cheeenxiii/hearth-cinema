//! The server that the viewer's films are on, and who the viewer is there.

use serde::{Deserialize, Serialize};

use crate::jellyfin::{Server, Session};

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

    pub fn server(&self) -> Server {
        Server::new(&self.address, &self.device)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use hearth_kit::files;

    #[test]
    fn an_account_is_found_again() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("new/account.json");
        assert!(files::read::<Account>(&file)?.is_none());

        let session: Session = serde_json::from_value(json!({ "viewer": "sam", "token": "key" }))?;
        let server = Server::new("http://nas:8096/", "device");
        files::keep(&file, &Account::new(&server, session.clone()))?;

        let account: Account = files::read(&file)?.ok_or("no account")?;
        assert!(account.session == session);
        assert_eq!(account.server().address(), "http://nas:8096");
        assert_eq!(account.server().device(), "device");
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
