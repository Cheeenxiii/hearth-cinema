//! Those who watch with each viewer, and who have agreed to share what they
//! have watched. Their session ends when the viewer watches without them, or as
//! soon as their server can be told.

use std::sync::{Mutex, MutexGuard, PoisonError};

use hearth_kit::jellyfin::Error;
use hearth_kit::jellyfin::account::Account;
use hearth_kit::notes::Notes;
use tracing::warn;

use crate::jellyfin::APPLICATION;

/// Before the names of the companions whose session is to end.
const LEAVING: &str = "leaving/";

pub struct Companions(Mutex<Notes<Account>>);

impl Companions {
    pub fn new(notes: Notes<Account>) -> Self {
        Self(Mutex::new(notes))
    }

    pub fn of(&self, viewer: &str) -> Option<Account> {
        self.notes().of(viewer)
    }

    /// The viewer watches with this companion from now on, or with nobody.
    pub fn keep(&self, viewer: &str, companion: Option<Account>) {
        let mut notes = self.notes();
        if let Some(last) = notes.of(viewer) {
            notes.put(&leaving(&last), Some(last));
        }
        let kept = match companion {
            Some(companion) => notes.keep(viewer, companion),
            None => notes.forget(viewer),
        };
        if let Err(error) = kept {
            warn!(%error, "the companion is not kept");
        }
    }

    /// Nobody watches with someone who has just signed in.
    pub fn dismiss(&self, companion: Account) {
        if let Err(error) = self.notes().keep(&leaving(&companion), companion) {
            warn!(%error, "a session that is to end is not kept");
        }
    }

    /// The server does not know the session of the companion any more.
    pub fn forget(&self, viewer: &str) {
        self.erase(viewer);
    }

    /// Ends the sessions of those with whom nobody watches any more. The
    /// servers that do not answer are told the next time.
    pub fn end_sessions(&self) {
        let leaving: Vec<_> = self
            .notes()
            .iter()
            .filter(|(name, _)| name.starts_with(LEAVING))
            .map(|(name, companion)| (name.to_owned(), companion.clone()))
            .collect();
        for (name, companion) in leaving {
            match companion.server(APPLICATION).sign_out(&companion.session) {
                Ok(()) | Err(Error::Refused) => self.erase(&name),
                Err(error) => warn!(%error, "the last companion is still signed in"),
            }
        }
    }

    fn erase(&self, name: &str) {
        if let Err(error) = self.notes().forget(name) {
            warn!(%error, "a companion is not forgotten");
        }
    }

    fn notes(&self) -> MutexGuard<'_, Notes<Account>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Each companion signs in as a device of their own, where a server keeps one
/// session for each viewer.
fn leaving(companion: &Account) -> String {
    let server = companion.server(APPLICATION);
    format!("{LEAVING}{}/{}", server.device(), companion.session.viewer)
}
