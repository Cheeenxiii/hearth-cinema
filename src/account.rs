//! The server that the viewer's films are on, and who the viewer is there.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::files;
use crate::jellyfin::{Server, Session};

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

    /// The account kept in `file`, if there is one.
    pub fn read(file: &Path) -> io::Result<Option<Self>> {
        match fs::read(file) {
            Ok(kept) => Ok(Some(serde_json::from_slice(&kept)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn keep(&self, file: &Path) -> io::Result<()> {
        files::replace(file, &serde_json::to_vec(self)?)
    }

    pub fn server(&self) -> Server {
        Server::new(&self.address, &self.device)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use serde_json::json;

    use super::*;

    #[test]
    fn an_account_is_found_again_and_hidden_from_other_users()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("new/account.json");
        assert!(Account::read(&file)?.is_none());

        let session: Session = serde_json::from_value(json!({ "viewer": "sam", "token": "key" }))?;
        let server = Server::new("http://nas:8096/", "device");
        Account::new(&server, session.clone()).keep(&file)?;

        let account = Account::read(&file)?.ok_or("no account")?;
        assert!(account.session == session);
        assert_eq!(account.server().address(), "http://nas:8096");
        assert_eq!(account.server().device(), "device");
        assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
        Ok(())
    }
}
