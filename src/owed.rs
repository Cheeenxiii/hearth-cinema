//! What a server has not been told yet of where its viewers are: they left a
//! video while it was away.

use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hearth_kit::notes::Notes;
use hearth_kit::owed;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::jellyfin::{Error, Heard, Moment, Server, Session};
use crate::places::Place;

pub type Debt = owed::Debt<Place, Mark>;
pub type Known = owed::Known<Place, Mark>;
pub use owed::Turn;

/// Tells the place of a video that a server has from any other. Not its date:
/// servers do not all change it with the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// In milliseconds.
    At(u64),
    Watched,
}

impl Mark {
    /// `None` for a video that starts from its beginning.
    pub fn new(seconds: f64, is_watched: bool) -> Option<Self> {
        if seconds > 0.0 {
            Some(Self::At((seconds * 1000.0).round() as u64))
        } else {
            is_watched.then_some(Self::Watched)
        }
    }
}

pub struct Owed(Mutex<owed::Owed<Place, Mark>>);

impl Owed {
    pub fn new(known: Notes<Known>) -> Self {
        Self(Mutex::new(owed::Owed::new(known)))
    }

    /// For the place where the viewer is now.
    pub fn turn(&self) -> Turn {
        self.owed().turn()
    }

    /// Remembers it on the disk, in case the server or the application goes away
    /// before it is told. `seen` is the mark in the library.
    pub fn note(
        &self,
        session: &Session,
        video: &str,
        place: Place,
        seen: Option<Mark>,
        turn: Turn,
    ) {
        keep(self.owed().note(&name(session, video), place, seen, turn));
    }

    /// The server may have taken it, without an answer.
    pub fn suspect(&self, session: &Session, video: &str, mark: Option<Mark>) {
        if let Some(mark) = mark {
            keep(self.owed().suspect(&name(session, video), mark));
        }
    }

    /// The server was told where the viewer is, at this turn if they were
    /// somewhere, and may make another place of it.
    pub fn settle(
        &self,
        server: &Server,
        session: &Session,
        video: &str,
        turn: Option<Turn>,
    ) -> Result<(), Error> {
        let mark = server.mark(session, video)?;
        let name = name(session, video);
        let mut owed = self.owed();
        keep(match turn {
            Some(turn) => owed.settle(&name, turn, mark),
            None => owed.hear(&name, mark),
        });
        Ok(())
    }

    /// Where the viewer left a video here, when they went on elsewhere too:
    /// `known` is the mark in the library.
    pub fn choice(&self, session: &Session, video: &str, known: Option<Mark>) -> Option<Place> {
        let debt = self.owed().of(&name(session, video))?;
        let is_choice = debt.place.position > 0.0 && !debt.is_last(known.as_ref());
        is_choice.then_some(debt.place)
    }

    /// The viewer knows of the place in the library, which has this mark, and
    /// starts the video from the one that they want.
    pub fn choose(&self, session: &Session, video: &str, seen: Option<Mark>) {
        keep(self.owed().choose(&name(session, video), None, seen));
    }

    /// Whether the server may be told where the viewer is: not when they went on
    /// elsewhere since. The start of a video does not hide the place before,
    /// which the server is told first.
    pub fn may_tell(
        &self,
        server: &Server,
        session: &Session,
        video: &str,
        moment: Moment,
    ) -> Result<bool, Error> {
        if moment == Moment::Start {
            return self.tell_of(server, session, video);
        }
        let Some(debt) = self.owed().of(&name(session, video)) else {
            return Ok(true);
        };
        Ok(debt.is_last(server.mark(session, video)?.as_ref()))
    }

    /// Tells what is owed of a video; false when the viewer went on elsewhere.
    fn tell_of(&self, server: &Server, session: &Session, video: &str) -> Result<bool, Error> {
        let name = name(session, video);
        let Some(debt) = self.owed().of(&name) else {
            return Ok(true);
        };
        let mark = match server.put_place(session, video, &debt) {
            // It has this video no more.
            Err(Error::Missing) => None,
            Err(error) => return Err(error),
            Ok(Heard::Elsewhere) => return Ok(false),
            Ok(Heard::Told(mark)) => mark,
        };
        keep(self.owed().pay(&name, &debt.place, mark));
        Ok(true)
    }

    /// Tells the server all that it does not know of this viewer.
    pub fn tell(&self, server: &Server, session: &Session) {
        let videos: Vec<_> = self
            .owed()
            .names()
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

    fn owed(&self) -> MutexGuard<'_, owed::Owed<Place, Mark>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn keep(kept: io::Result<()>) {
    if let Err(error) = kept {
        warn!(%error, "the place in the film is not kept");
    }
}

fn name(session: &Session, video: &str) -> String {
    format!("{}/{video}", session.viewer)
}
