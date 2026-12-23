//! The server that the viewer's films are on, and who the viewer is there.

use serde::{Deserialize, Serialize};

use crate::jellyfin::{Server, Session};

/// Kept from one run to the next.
#[derive(Clone, Serialize, Deserialize)]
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
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use serde_json::json;

    use super::*;
    use crate::files;

    #[test]
    fn an_account_is_found_again_and_hidden_from_other_users()
    -> Result<(), Box<dyn std::error::Error>> {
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
        assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
        Ok(())
    }
}
