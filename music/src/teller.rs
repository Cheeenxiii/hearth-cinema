//! Tells the server what the listener hears, and keeps for later what it cannot be
//! told now.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hearth_kit::files;
use hearth_kit::worker::Worker;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::hearing::Heard;
use crate::server::{Error, Moment, Server};
use crate::track::Track;

/// More than anyone hears while their server is away.
const MOST_OWED: usize = 10_000;

/// A song that was heard since this time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Play {
    song: String,
    since: Timestamp,
}

/// The plays that the server is still to be told.
struct Owed {
    /// Never held for long.
    plays: Mutex<Vec<Play>>,
    /// Held while it is written.
    file: Mutex<PathBuf>,
}

pub struct Teller {
    owed: Arc<Owed>,
    /// The last song whose start the server took.
    started: Arc<Mutex<Option<Play>>>,
    /// Tells it all in order.
    worker: Worker,
    /// Writes the file, however long the server takes to answer.
    keeper: Worker,
}

impl Teller {
    /// What the server is owed is kept in a file.
    pub fn open(file: PathBuf) -> io::Result<Self> {
        let plays = files::read(&file).unwrap_or_else(|error| {
            warn!(%error, "what the server is owed is lost");
            None
        });
        Ok(Self {
            owed: Arc::new(Owed {
                plays: Mutex::new(plays.unwrap_or_default()),
                file: Mutex::new(file),
            }),
            started: Arc::default(),
            worker: Worker::new("telling")?,
            keeper: Worker::new("owed")?,
        })
    }

    /// Tells the server that a song comes from.
    pub fn tell(&self, track: &Track, heard: Heard) {
        let Some(server) = track.server().cloned() else {
            return;
        };
        let song = track.song().id.clone();
        match heard {
            Heard::Started(since) => {
                let started = Arc::clone(&self.started);
                self.worker.run(move || {
                    let is_told = say(&*server, &song, Moment::Started);
                    *lock(&started) = is_told.then_some(Play { song, since });
                });
            }
            Heard::Stopped(place) => self.worker.run(move || {
                say(&*server, &song, Moment::Stopped(place));
            }),
            Heard::Enough(since) => {
                let mut plays = lock(&self.owed.plays);
                plays.push(Play { song, since });
                let extra = plays.len().saturating_sub(MOST_OWED);
                plays.drain(..extra);
                drop(plays);
                self.keep();
                self.settle(server);
            }
        }
    }

    /// Tells the server what it is owed so far.
    pub fn settle(&self, server: Arc<dyn Server>) {
        let plays = lock(&self.owed.plays).clone();
        if plays.is_empty() {
            return;
        }
        let owed = Arc::clone(&self.owed);
        let started = Arc::clone(&self.started);
        self.worker.run(move || {
            for play in plays {
                // Told since, or owed to a server that was left.
                if !lock(&owed.plays).contains(&play) {
                    continue;
                }
                let start_is_known = lock(&started).as_ref() == Some(&play);
                let since = play.since;
                let played = Moment::Played {
                    since,
                    start_is_known,
                };
                match server.tell_of(&play.song, played) {
                    Err(Error::Http(error)) if error.is_absence() => break,
                    // It may have this song no more.
                    Err(error) => warn!(%error, "the server does not count a song"),
                    Ok(()) => {}
                }
                lock(&owed.plays).retain(|other| *other != play);
                owed.keep();
            }
        });
    }

    /// The listener left their server.
    pub fn forget(&self) {
        lock(&self.owed.plays).clear();
        self.keep();
    }

    fn keep(&self) {
        let owed = Arc::clone(&self.owed);
        self.keeper.run(move || owed.keep());
    }
}

impl Owed {
    fn keep(&self) {
        let file = lock(&self.file);
        let plays = lock(&self.plays).clone();
        if let Err(error) = files::keep(&file, &plays) {
            warn!(%error, "what the server is owed is not kept");
        }
    }
}

/// Whether the server took it.
fn say(server: &dyn Server, song: &str, moment: Moment) -> bool {
    let told = server.tell_of(song, moment);
    told.inspect_err(|error| warn!(%error, "the server does not know what plays"))
        .is_ok()
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Clue, Song};
    use crate::lyrics::Lyrics;
    use crate::server::{Playlist, Result, Row};
    use crate::track::Source;
    use hearth_kit::http;

    /// Notes what it is told, unless it is away.
    #[derive(Default)]
    struct Noting {
        is_away: Mutex<bool>,
        told: Mutex<Vec<(String, Moment)>>,
    }

    impl Noting {
        fn leave(&self, is_away: bool) {
            *lock(&self.is_away) = is_away;
        }

        fn take(&self) -> Vec<(String, Moment)> {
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
            Ok(Vec::new())
        }

        fn playlist(&self, _: &str) -> Result<Vec<Song>> {
            Ok(Vec::new())
        }

        fn list(&self) -> Result<Vec<Song>> {
            Ok(Vec::new())
        }

        fn put_in_list(&self, _: &str, _: bool) -> Result<()> {
            Ok(())
        }

        fn lyrics(&self, _: &str) -> Result<Option<Lyrics>> {
            Ok(None)
        }

        fn cover(&self, _: &str, _: u32) -> Result<Option<Vec<u8>>> {
            Ok(None)
        }

        fn tell_of(&self, song: &str, moment: Moment) -> Result<()> {
            if *lock(&self.is_away) {
                return Err(http::Error::Starting.into());
            }
            let mut told = lock(&self.told);
            told.push((song.to_owned(), moment));
            Ok(())
        }

        fn address_of(&self, _: &str) -> String {
            String::new()
        }
    }

    const SINCE: Timestamp = Timestamp::UNIX_EPOCH;

    fn played(song: &str, start_is_known: bool) -> (String, Moment) {
        let since = SINCE;
        let moment = Moment::Played {
            since,
            start_is_known,
        };
        (song.to_owned(), moment)
    }

    fn song(server: &Arc<Noting>, id: &str) -> Track {
        let song = Song {
            id: id.to_owned(),
            ..Song::default()
        };
        Track::new(song, Source::Server(Arc::clone(server) as Arc<dyn Server>))
    }

    #[test]
    fn what_was_heard_while_the_server_was_away_is_told_later() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("owed.json");
        let server = Arc::new(Noting::default());
        let (one, other) = (song(&server, "one"), song(&server, "other"));
        // Dropped, it has done it all.
        let teller = Teller::open(file.clone())?;
        teller.tell(&one, Heard::Started(SINCE));
        teller.tell(&one, Heard::Enough(SINCE));
        drop(teller);
        let started = ("one".to_owned(), Moment::Started);
        assert_eq!(server.take(), [started, played("one", true)]);

        server.leave(true);
        let teller = Teller::open(file.clone())?;
        teller.tell(&other, Heard::Started(SINCE));
        teller.tell(&other, Heard::Enough(SINCE));
        drop(teller);
        server.leave(false);
        let teller = Teller::open(file.clone())?;
        teller.settle(Arc::clone(&server) as Arc<dyn Server>);
        teller.settle(Arc::clone(&server) as Arc<dyn Server>);
        drop(teller);
        assert_eq!(server.take(), [played("other", false)]);
        Ok(())
    }

    #[test]
    fn a_server_that_was_left_is_owed_nothing() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let server = Arc::new(Noting::default());
        server.leave(true);
        let teller = Teller::open(directory.path().join("owed.json"))?;
        teller.tell(&song(&server, "one"), Heard::Enough(SINCE));
        teller.forget();
        teller.settle(Arc::clone(&server) as Arc<dyn Server>);
        drop(teller);
        server.leave(false);
        let teller = Teller::open(directory.path().join("owed.json"))?;
        teller.settle(Arc::clone(&server) as Arc<dyn Server>);
        drop(teller);
        assert_eq!(server.take(), []);
        Ok(())
    }

    #[test]
    fn a_server_that_does_not_answer_loses_nothing() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("owed.json");
        let server = Arc::new(Noting::default());
        let (one, other) = (song(&server, "one"), song(&server, "other"));
        let teller = Teller::open(file.clone())?;
        let answers = lock(&server.is_away);
        for song in [&one, &other] {
            teller.tell(song, Heard::Started(SINCE));
            teller.tell(song, Heard::Enough(SINCE));
        }
        while !teller.keeper.is_idle() {
            std::thread::yield_now();
        }
        let owed: Option<Vec<Play>> = files::read(&file)?;
        assert_eq!(owed.map(|plays| plays.len()), Some(2));
        drop(answers);
        drop(teller);
        let expected = ["one", "other"].map(|song| {
            let started = (song.to_owned(), Moment::Started);
            [started, played(song, true)]
        });
        assert_eq!(server.take(), expected.concat());
        assert_eq!(files::read::<Vec<Play>>(&file)?, Some(Vec::new()));
        Ok(())
    }
}
