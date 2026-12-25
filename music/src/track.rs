//! A song that can play, wherever it is kept.

use std::fmt::{self, Debug, Formatter};
use std::io;
use std::sync::Arc;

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
    Server(Arc<dyn Server>),
}

/// Two of them are the same only when one was cloned from the other.
#[derive(Clone)]
pub struct Track(Arc<(Song, Source)>);

impl Track {
    pub fn new(song: Song, source: Source) -> Self {
        Self(Arc::new((song, source)))
    }

    pub fn song(&self) -> &Song {
        &self.0.0
    }

    /// What the player opens. That of a server can let anyone in: it must not be
    /// written down.
    pub fn address(&self) -> String {
        match &self.0.1 {
            Source::Drive(found) => found.path.to_string_lossy().into_owned(),
            Source::Server(server) => server.address_of(&self.song().id),
        }
    }

    /// Reads the file of its cover. A server gives it as wide as this at most.
    pub fn cover(&self, width: u32) -> Result<Option<Vec<u8>>, Error> {
        match (&self.0.1, &self.song().cover) {
            (Source::Drive(found), _) => Ok(found.cover()?),
            (Source::Server(server), Some(name)) => Ok(server.cover(name, width)?),
            (Source::Server(_), None) => Ok(None),
        }
    }

    pub fn lyrics(&self) -> Result<Option<Lyrics>, Error> {
        match &self.0.1 {
            Source::Drive(found) => Ok(found.lyrics()?),
            Source::Server(server) => Ok(server.lyrics(&self.song().id)?),
        }
    }
}

impl PartialEq for Track {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Debug for Track {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Track({})", self.song().title)
    }
}
