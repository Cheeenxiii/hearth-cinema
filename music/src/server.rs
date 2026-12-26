//! The music of a server at home, whichever kind it is.

pub mod account;
pub mod jellyfin;
pub mod subsonic;

use std::collections::HashSet;
use std::time::Duration;

use hearth_kit::copying::{Halt, Part};
use hearth_kit::http::{self, LARGEST_ANSWER};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tracing::warn;
use ureq::http::Response;
use ureq::{Body, http::header::CONTENT_TYPE};

use crate::library::{Clue, Song};
use crate::lyrics::Lyrics;

const SONGS_PER_REQUEST: usize = 500;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] http::Error),
    /// Its listeners are kept elsewhere, and it only takes their password.
    #[error("the server does not take tokens")]
    NoTokens,
    #[error("the server fails: {message} ({code})")]
    Failed { code: u32, message: String },
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        let error = match error {
            Error::Http(error) => error,
            Error::NoTokens => http::Error::Refused,
            error => http::Error::Failed(ureq::Error::Other(Box::new(error))),
        };
        error.into()
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    PlayedLately,
    AddedLately,
}

/// What happens to a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Started,
    /// Before its end, at this place. Another that starts says as much.
    Stopped(Duration),
    /// Long enough to count. It can be told late.
    Played {
        since: Timestamp,
        /// Whether the server took that it [started](Self::Started).
        start_is_known: bool,
    },
}

/// A server where a listener is signed in. Its calls block.
pub trait Server: Send + Sync {
    /// All that the listener may play.
    fn songs(&self) -> Result<Vec<Song>>;

    /// For [`Library::row`](crate::library::Library::row), which shows them.
    fn row(&self, row: Row) -> Result<Vec<Clue>>;

    fn playlists(&self) -> Result<Vec<Playlist>>;

    fn playlist(&self, id: &str) -> Result<Vec<Song>>;

    /// The songs of the listener's own list.
    fn list(&self) -> Result<Vec<Song>>;

    fn put_in_list(&self, song: &str, is_in: bool) -> Result<()>;

    fn lyrics(&self, song: &str) -> Result<Option<Lyrics>>;

    /// The [cover](Song::cover) with this name, as wide as this at most; `None`
    /// when it is not there.
    fn cover(&self, name: &str, width: u32) -> Result<Option<Vec<u8>>>;

    fn tell_of(&self, song: &str, moment: Moment) -> Result<()>;

    /// Where the file of a song is, as the server has it. It can let anyone in:
    /// it must not be written down.
    fn address_of(&self, song: &str) -> String;

    /// The same file from `start` on, as [`Part::request`] asks for it.
    fn part(&self, song: &str, start: u64, length: u64, version: Option<&str>) -> Result<Part>;
}

/// Reads all the songs, from pages that start after so many songs.
fn all_pages(page: impl Fn(usize) -> Result<Vec<Song>>) -> Result<Vec<Song>> {
    let mut songs = Vec::new();
    let mut known = HashSet::new();
    loop {
        let before = songs.len();
        // Pages overlap when the server gave fewer songs than it counted.
        let page = page(before)?.into_iter();
        songs.extend(page.filter(|song| known.insert(song.id.clone())));
        if songs.len() == before {
            return Ok(songs);
        }
    }
}

fn is_picture(answer: &Response<Body>) -> bool {
    is_of(answer, &["image/"])
}

/// Whether the server says something in place of the file that it was asked for.
fn is_said(answer: &Response<Body>) -> bool {
    is_of(answer, &["text/", "application/json"])
}

/// Whether its type starts with one of these.
fn is_of(answer: &Response<Body>, kinds: &[&str]) -> bool {
    let kind = answer.headers().get(CONTENT_TYPE);
    kind.is_some_and(|kind| {
        kinds
            .iter()
            .any(|it| kind.as_bytes().starts_with(it.as_bytes()))
    })
}

fn picture(mut answer: Response<Body>) -> http::Result<Vec<u8>> {
    let body = answer.body_mut().with_config().limit(LARGEST_ANSWER);
    Ok(body.read_to_vec()?)
}

/// Takes a value as missing when it is null, or not what it should be.
fn lenient<'a, T: DeserializeOwned + Default, D: Deserializer<'a>>(
    value: D,
) -> std::result::Result<T, D::Error> {
    let value = Value::deserialize(value)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// Leaves out what cannot be read, rather than losing the others.
fn whole<'a, T: DeserializeOwned, D: Deserializer<'a>>(
    all: D,
) -> std::result::Result<Vec<T>, D::Error> {
    let all = Option::<Vec<Value>>::deserialize(all)?.unwrap_or_default();
    let read = all.into_iter().filter_map(|it| {
        serde_json::from_value(it)
            .inspect_err(|error| warn!(%error, "something of the server is left out"))
            .ok()
    });
    Ok(read.collect())
}

#[cfg(test)]
pub mod test {
    use super::*;
    use crate::downloads::Copies;
    use crate::track::{Source, Track};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    type Failure = fn() -> http::Error;

    /// Notes what it is told, unless it fails.
    #[derive(Default)]
    pub struct Noting {
        /// Their titles, which are their identifiers too, and why one fails. The
        /// others have one song.
        playlists: Vec<(&'static str, Option<Failure>)>,
        pub failure: Mutex<Option<Failure>>,
        told: Mutex<Vec<(String, Moment)>>,
        listed: Mutex<Vec<(String, bool)>>,
    }

    impl Noting {
        pub fn with_playlists(playlists: impl Into<Vec<(&'static str, Option<Failure>)>>) -> Self {
            Self {
                playlists: playlists.into(),
                ..Self::default()
            }
        }

        pub fn fail_with(&self, failure: Option<Failure>) {
            *lock(&self.failure) = failure;
        }

        pub fn take_listed(&self) -> Vec<(String, bool)> {
            std::mem::take(&mut lock(&self.listed))
        }

        pub fn take(&self) -> Vec<(String, Moment)> {
            std::mem::take(&mut lock(&self.told))
        }
    }

    impl Server for Noting {
        fn songs(&self) -> Result<Vec<Song>> {
            Ok(Vec::new())
        }

        fn row(&self, _: Row) -> Result<Vec<Clue>> {
            Ok(Vec::new())
        }

        fn playlists(&self) -> Result<Vec<Playlist>> {
            let playlists = self.playlists.iter().map(|(title, _)| Playlist {
                id: (*title).to_owned(),
                title: (*title).to_owned(),
            });
            Ok(playlists.collect())
        }

        fn playlist(&self, id: &str) -> Result<Vec<Song>> {
            let mut playlists = self.playlists.iter();
            match playlists.find(|(title, _)| *title == id) {
                Some((_, None)) => Ok(vec![Song::default()]),
                Some((_, Some(failure))) => Err(failure().into()),
                None => Err(http::Error::Missing.into()),
            }
        }

        fn list(&self) -> Result<Vec<Song>> {
            Ok(Vec::new())
        }

        fn put_in_list(&self, song: &str, is_in: bool) -> Result<()> {
            if let Some(failure) = *lock(&self.failure) {
                return Err(failure().into());
            }
            lock(&self.listed).push((song.to_owned(), is_in));
            Ok(())
        }

        fn lyrics(&self, _: &str) -> Result<Option<Lyrics>> {
            Ok(None)
        }

        fn cover(&self, _: &str, _: u32) -> Result<Option<Vec<u8>>> {
            Ok(None)
        }

        fn tell_of(&self, song: &str, moment: Moment) -> Result<()> {
            if let Some(failure) = *lock(&self.failure) {
                return Err(failure().into());
            }
            let mut told = lock(&self.told);
            told.push((song.to_owned(), moment));
            Ok(())
        }

        fn address_of(&self, _: &str) -> String {
            String::new()
        }

        fn part(&self, _: &str, _: u64, _: u64, _: Option<&str>) -> Result<Part> {
            Err(http::Error::Missing.into())
        }
    }

    fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
        shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn song(server: &Arc<Noting>, id: &str) -> Track {
        let song = Song {
            id: id.to_owned(),
            ..Song::default()
        };
        let server = Arc::clone(server) as Arc<dyn Server>;
        Track::new(song, Source::Server(server, Copies::default(), None))
    }
}
