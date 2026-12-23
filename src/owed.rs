//! What a server has not been told yet of where its viewers are: they left a
//! video while it was away.

use std::sync::{Mutex, MutexGuard, PoisonError};

use tracing::warn;

use crate::jellyfin::{Error, Server, Session};
use crate::notes::Notes;
use crate::places::Place;

pub struct Owed(Mutex<Notes<Place>>);

impl Owed {
    pub fn new(notes: Notes<Place>) -> Self {
        Self(Mutex::new(notes))
    }

    /// Remembers it on the disk, in case the server or the application goes away
    /// before it is told.
    pub fn note(&self, session: &Session, video: &str, place: Place) {
        if let Err(error) = self.notes().keep(&name(session, video), place) {
            warn!(%error, "the place in the film is not kept");
        }
    }

    /// The server knows.
    pub fn settle(&self, session: &Session, video: &str) {
        if let Err(error) = self.notes().forget(&name(session, video)) {
            warn!(%error, "the server will be told the place in the film again");
        }
    }

    /// Tells the server all that it does not know of this viewer. What they
    /// watched elsewhere since then stays.
    pub fn tell(&self, server: &Server, session: &Session) -> Result<(), Error> {
        let owed: Vec<_> = self
            .notes()
            .iter()
            .filter_map(|(name, place)| {
                let (viewer, video) = name.split_once('/')?;
                (viewer == session.viewer).then(|| (video.to_owned(), place.clone()))
            })
            .collect();
        for (video, place) in owed {
            match server.put_place(session, &video, &place) {
                Ok(()) => self.settle(session, &video),
                Err(error) if error.is_absence() || matches!(error, Error::Refused) => {
                    return Err(error);
                }
                // It has this video no more.
                Err(Error::Failed(ureq::Error::StatusCode(404))) => self.settle(session, &video),
                Err(error) => warn!(%error, "the server does not take the place in a film"),
            }
        }
        Ok(())
    }

    fn notes(&self) -> MutexGuard<'_, Notes<Place>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn name(session: &Session, video: &str) -> String {
    format!("{}/{video}", session.viewer)
}
