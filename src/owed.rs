//! What a server has not been told yet of where its viewers are: they left a
//! video while it was away.

use std::sync::{Mutex, MutexGuard, PoisonError};

use hearth_kit::notes::Notes;
use tracing::warn;

use crate::jellyfin::{Error, Server, Session};
use crate::places::Place;

pub struct Owed(Mutex<Notes<Place>>);

impl Owed {
    pub fn new(notes: Notes<Place>) -> Self {
        Self(Mutex::new(notes))
    }

    /// Remembers it on the disk, in case the server or the application goes away
    /// before it is told. A later place stays.
    pub fn note(&self, session: &Session, video: &str, place: Place) {
        let mut notes = self.notes();
        let name = name(session, video);
        if notes.of(&name).is_some_and(|noted| noted.date > place.date) {
            return;
        }
        if let Err(error) = notes.keep(&name, place) {
            warn!(%error, "the place in the film is not kept");
        }
    }

    /// The server knows of this place; the viewer may have left at another one
    /// since.
    pub fn settle(&self, session: &Session, video: &str, told: &Place) {
        let mut notes = self.notes();
        let name = name(session, video);
        if notes.of(&name).as_ref() == Some(told)
            && let Err(error) = notes.forget(&name)
        {
            warn!(%error, "the server will be told the place in the film again");
        }
    }

    /// Tells the server what it does not know of this viewer in a video.
    pub fn tell_of(&self, server: &Server, session: &Session, video: &str) -> Result<(), Error> {
        let Some(place) = self.notes().of(&name(session, video)) else {
            return Ok(());
        };
        match server.put_place(session, video, &place) {
            // It has this video no more.
            Err(Error::Failed(ureq::Error::StatusCode(404))) => {}
            told => told?,
        }
        self.settle(session, video, &place);
        Ok(())
    }

    /// Tells the server all that it does not know of this viewer.
    pub fn tell(&self, server: &Server, session: &Session) {
        let videos: Vec<_> = self
            .notes()
            .iter()
            .filter_map(|(name, _)| name.split_once('/'))
            .filter(|(viewer, _)| *viewer == session.viewer)
            .map(|(_, video)| video.to_owned())
            .collect();
        for video in videos {
            if let Err(error) = self.tell_of(server, session, &video) {
                warn!(%error, "the server does not know the place in a film");
                if error.is_absence() {
                    return;
                }
            }
        }
    }

    fn notes(&self) -> MutexGuard<'_, Notes<Place>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn name(session: &Session, video: &str) -> String {
    format!("{}/{video}", session.viewer)
}
