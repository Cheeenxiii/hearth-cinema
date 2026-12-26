//! A song that can play, wherever it is kept.

use hearth_kit::covers::AccountCovers;
use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::downloads::Copies;
use crate::drive::Found;
use crate::library::Song;
use crate::lyrics::Lyrics;
use crate::server::{self, Server};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    File(#[from] io::Error),
    #[error(transparent)]
    Server(#[from] server::Error),
}

#[derive(Clone)]
pub enum Source {
    Drive(Found),
    /// What was copied of it comes from the disk, and so do the covers that are kept
    /// of this listener.
    Server(Arc<dyn Server>, Copies, Option<Arc<AccountCovers>>),
}

/// Two of them are the same only when one was cloned from the other.
#[derive(Clone)]
pub struct Track(Arc<Inner>);

struct Inner {
    song: Song,
    source: Source,
    number: u64,
}

impl Track {
    pub fn new(song: Song, source: Source) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(Arc::new(Inner {
            song,
            source,
            number: NEXT.fetch_add(1, Ordering::Relaxed),
        }))
    }

    /// Tells it apart from the others, as long as the application runs.
    pub fn number(&self) -> u64 {
        self.0.number
    }

    pub fn song(&self) -> &Song {
        &self.0.song
    }

    /// The one that has it.
    pub fn server(&self) -> Option<&Arc<dyn Server>> {
        match &self.0.source {
            Source::Drive(_) => None,
            Source::Server(server, ..) => Some(server),
        }
    }

    /// What the player opens. That of a server can let anyone in: it must not be
    /// written down.
    pub fn address(&self) -> String {
        match &self.0.source {
            Source::Drive(found) => found.path.to_string_lossy().into_owned(),
            Source::Server(server, copies, _) => {
                let id = &self.song().id;
                copies.of(id).map_or_else(
                    || server.address_of(id),
                    |copy| copy.file.to_string_lossy().into_owned(),
                )
            }
        }
    }

    /// The same for the songs that a server gives one cover.
    pub fn cover_name(&self) -> String {
        let song = self.song();
        song.cover.as_ref().unwrap_or(&song.id).clone()
    }

    /// Reads the file of its cover. A server gives it as wide as this at most.
    pub fn cover(&self, width: u32) -> Result<Option<Vec<u8>>, Error> {
        match (&self.0.source, &self.song().cover) {
            (Source::Drive(found), _) => Ok(found.cover()?),
            (Source::Server(server, copies, covers), Some(name)) => {
                if let Some(file) = copies.cover(name) {
                    return Ok(Some(fs::read(file)?));
                }
                let Some(covers) = covers else {
                    return Ok(server.cover(name, width)?);
                };
                let (server, asked) = (Arc::clone(server), name.clone());
                Ok(covers.get(name, move || server.cover(&asked, width))?)
            }
            (Source::Server(..), None) => Ok(None),
        }
    }

    pub fn lyrics(&self) -> Result<Option<Lyrics>, Error> {
        match &self.0.source {
            Source::Drive(found) => Ok(found.lyrics()?),
            Source::Server(server, copies, _) => match copies.of(&self.song().id) {
                Some(copy) => Ok(copy.lyrics()?),
                None => Ok(server.lyrics(&self.song().id)?),
            },
        }
    }
}

impl PartialEq for Track {
    fn eq(&self, other: &Self) -> bool {
        self.number() == other.number()
    }
}

impl Debug for Track {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Track({})", self.song().title)
    }
}

#[cfg(test)]
pub(crate) mod test {
    use super::*;

    /// One of a drive, whose file is not there.
    pub(crate) fn track(song: Song) -> Track {
        let found = Found {
            path: song.id.clone().into(),
            place: song.id.clone().into(),
            id: song.id.clone(),
            written: None,
        };
        Track::new(song, Source::Drive(found))
    }
}
