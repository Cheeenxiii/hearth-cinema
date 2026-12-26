//! The server that the listener linked, and who they are there.

use std::fmt;
use std::panic::resume_unwind;
use std::sync::Arc;
use std::thread;

use hearth_kit::address::first;
use hearth_kit::http;
use hearth_kit::jellyfin as kit;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Result, Server, jellyfin, subsonic};

/// Never shown, not even in a journal.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(pub String);

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Password")
    }
}

/// A server that answered, before anyone signs in.
#[derive(Debug, Clone)]
pub enum Found {
    Jellyfin(kit::Server),
    Subsonic(subsonic::Found),
}

impl Found {
    /// As its listeners know it.
    pub fn name(&self) -> &str {
        match self {
            Self::Jellyfin(_) => "Jellyfin",
            Self::Subsonic(found) => &found.name,
        }
    }
}

/// Looks for a server of any kind at an address as the listener types it.
pub fn find(typed: &str) -> http::Result<Found> {
    let device = Uuid::new_v4().to_string();
    // Each takes its time when nothing answers.
    let (jellyfin, subsonic) = thread::scope(|scope| {
        let jellyfin = scope.spawn(|| kit::Server::at(jellyfin::APPLICATION, typed, &device));
        let subsonic = subsonic::at(typed);
        let jellyfin = jellyfin.join();
        (
            jellyfin.unwrap_or_else(|panic| resume_unwind(panic)),
            subsonic,
        )
    });
    let found = [jellyfin.map(Found::Jellyfin), subsonic.map(Found::Subsonic)];
    first(found.into_iter())
}

/// A listener who is signed in, to be kept from one run to the next.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// As [`Found::name`].
    pub server: String,
    /// The one that the listener typed.
    pub name: String,
    access: Access,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Access {
    Jellyfin(kit::Account),
    Subsonic(subsonic::Account),
}

impl fmt::Debug for Account {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never what lets them in: this may end up in a journal.
        write!(formatter, "Account({})", self.server)
    }
}

impl Account {
    pub fn address(&self) -> String {
        match &self.access {
            Access::Jellyfin(account) => {
                let server = account.server(jellyfin::APPLICATION);
                server.address().to_owned()
            }
            Access::Subsonic(account) => account.address.clone(),
        }
    }

    /// Tells the listener apart from all the others, whatever their server.
    pub fn listener(&self) -> String {
        match &self.access {
            // It does not change with the address of the server.
            Access::Jellyfin(account) => account.session.viewer.clone(),
            Access::Subsonic(account) => {
                format!("{}/{}", account.address, account.name.to_lowercase())
            }
        }
    }

    /// Whether they are of the same listener of the same server.
    pub fn is_same(&self, other: &Self) -> bool {
        // No server tells two listeners apart by their capitals.
        self.name.to_lowercase() == other.name.to_lowercase() && self.address() == other.address()
    }

    pub fn open(&self) -> Arc<dyn Server> {
        match self.access.clone() {
            Access::Jellyfin(account) => Arc::new(jellyfin::Server::new(
                account.server(jellyfin::APPLICATION),
                account.session,
            )),
            Access::Subsonic(account) => Arc::new(subsonic::Server::new(account)),
        }
    }

    /// Tells the server that this account is of no use any more.
    pub fn sign_out(&self) -> Result<()> {
        if let Access::Jellyfin(account) = &self.access {
            let server = account.server(jellyfin::APPLICATION);
            server.sign_out(&account.session)?;
        }
        Ok(())
    }
}

pub fn sign_in(found: &Found, name: &str, password: &Password) -> Result<Account> {
    let access = match found {
        Found::Jellyfin(server) => {
            let session = server.sign_in(name, &password.0)?;
            Access::Jellyfin(kit::Account::new(server, session))
        }
        Found::Subsonic(found) => {
            let account = subsonic::Account::new(&found.address, name, &password.0);
            subsonic::Server::new(account.clone()).greet()?;
            Access::Subsonic(account)
        }
    };
    Ok(Account {
        server: found.name().to_owned(),
        name: name.to_owned(),
        access,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(address: &str, name: &str, password: &str) -> Account {
        Account {
            server: "Navidrome".to_owned(),
            name: name.to_owned(),
            access: Access::Subsonic(subsonic::Account::new(address, name, password)),
        }
    }

    #[test]
    fn a_listener_who_signs_in_again_is_the_same() {
        let ada = account("http://nas", "Ada", "secret");
        assert!(ada.is_same(&account("http://nas", "ada", "another")));
        assert!(!ada.is_same(&account("http://nas", "Bo", "secret")));
        assert!(!ada.is_same(&account("http://other", "Ada", "secret")));
        let listener = |name| account("http://nas", name, "secret").listener();
        assert_eq!(listener("ada"), ada.listener());
        assert_ne!(listener("Bo"), ada.listener());
    }
}
