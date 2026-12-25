//! What a server has not been told yet of where its viewers are: they left a
//! video while it was away.

use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hearth_kit::notes::Notes;
use hearth_kit::owed;
use jiff::Timestamp;
use tracing::warn;

use crate::jellyfin::{Error, Heard, Server, Session};
use crate::places::Place;

/// The mark of a place is when the server says that the video was last played.
pub type Debt = owed::Debt<Place, Timestamp>;
pub use owed::Turn;

pub struct Owed(Mutex<owed::Owed<Place, Timestamp>>);

impl Owed {
    pub fn new(notes: Notes<Debt>) -> Self {
        Self(Mutex::new(owed::Owed::new(notes)))
    }

    /// For the place where the viewer is now.
    pub fn turn(&self) -> Turn {
        self.owed().turn()
    }

    /// Remembers it on the disk, in case the server or the application goes away
    /// before it is told. `since` is the mark in the library.
    pub fn note(
        &self,
        session: &Session,
        video: &str,
        place: Place,
        since: Option<Timestamp>,
        turn: Turn,
    ) {
        let name = name(session, video);
        if let Err(error) = self.owed().note(&name, place, since, turn) {
            warn!(%error, "the place in the film is not kept");
        }
    }

    /// The server knows of the place of this turn.
    pub fn settle(&self, session: &Session, video: &str, turn: Turn) {
        keep(self.owed().settle(&name(session, video), turn));
    }

    /// Where the viewer left a video here, when they went on elsewhere too.
    pub fn choice(&self, session: &Session, video: &str) -> Option<Place> {
        let debt = self.owed().of(&name(session, video))?;
        debt.elsewhere.then_some(debt.place)
    }

    /// The viewer starts a video, from the place that they chose: the server is
    /// told of the one before, unless it has another since.
    pub fn begin(&self, server: &Server, session: &Session, video: &str) -> Result<(), Error> {
        self.tell_of(server, session, video)?;
        keep(self.owed().forget(&name(session, video)));
        Ok(())
    }

    /// The server was told where the viewer is, and gives another mark.
    pub fn hear(&self, server: &Server, session: &Session, video: &str) -> Result<(), Error> {
        if let Some(mark) = server.last_played(session, video)? {
            keep(self.owed().hear(&name(session, video), mark));
        }
        Ok(())
    }

    fn tell_of(&self, server: &Server, session: &Session, video: &str) -> Result<(), Error> {
        let name = name(session, video);
        let Some(debt) = self.owed().of(&name).filter(|debt| !debt.elsewhere) else {
            return Ok(());
        };
        let heard = match server.put_place(session, video, &debt) {
            // It has this video no more.
            Err(Error::Missing) => None,
            heard => Some(heard?),
        };
        let mut owed = self.owed();
        // The viewer may have left at another place since.
        let is_same = owed.of(&name).as_ref() == Some(&debt);
        match heard {
            Some(Heard::Elsewhere) => {
                keep(owed.leave(&name));
                return Ok(());
            }
            Some(Heard::Told(mark)) => keep(owed.hear(&name, mark)),
            None => {}
        }
        if is_same {
            keep(owed.forget(&name));
        }
        Ok(())
    }

    /// Tells the server all that it does not know of this viewer.
    pub fn tell(&self, server: &Server, session: &Session) {
        let videos: Vec<_> = self
            .owed()
            .due()
            .filter_map(|name| name.split_once('/'))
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

    fn owed(&self) -> MutexGuard<'_, owed::Owed<Place, Timestamp>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn keep(kept: io::Result<()>) {
    if let Err(error) = kept {
        warn!(%error, "the server will be told the place in the film again");
    }
}

fn name(session: &Session, video: &str) -> String {
    format!("{}/{video}", session.viewer)
}
