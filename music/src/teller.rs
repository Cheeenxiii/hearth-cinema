//! Tells the server what the listener hears, and keeps for later what it cannot be
//! told now.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hearth_kit::files;
use hearth_kit::http;
use hearth_kit::worker::Worker;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::hearing::Heard;
use crate::server::account::Account;
use crate::server::{Error, Moment, Server};
use crate::track::Track;

/// More than anyone hears while their server is away.
const MOST_OWED: usize = 10_000;

/// A song that was heard since this time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Play {
    song: String,
    since: Timestamp,
    /// The server took that it started.
    #[serde(default)]
    start_is_known: bool,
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
    /// The last song whose start the server took, and since when.
    started: Arc<Mutex<Option<(String, Timestamp)>>>,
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
                    *lock(&started) = is_told.then_some((song, since));
                });
            }
            Heard::Stopped(place) => self.worker.run(move || {
                say(&*server, &song, Moment::Stopped(place));
            }),
            Heard::Enough(since) => {
                let mut plays = lock(&self.owed.plays);
                plays.push(Play {
                    song: song.clone(),
                    since,
                    start_is_known: false,
                });
                let extra = plays.len().saturating_sub(MOST_OWED);
                plays.drain(..extra);
                drop(plays);
                self.keep();
                let started = Arc::clone(&self.started);
                let owed = Arc::clone(&self.owed);
                self.worker.run(move || {
                    let play = (song, since);
                    if lock(&started).as_ref() == Some(&play) {
                        owed.know_start(&play);
                    }
                });
                self.settle(move || server);
            }
        }
    }

    /// Tells the server what it is owed so far.
    pub fn settle(&self, open: impl FnOnce() -> Arc<dyn Server> + Send + 'static) {
        let plays = lock(&self.owed.plays).iter().map(Play::key).collect();
        let owed = Arc::clone(&self.owed);
        self.worker.run(move || owed.settle(open, plays));
    }

    /// What is owed is for a server that the listener left.
    pub fn forget(&self) {
        lock(&self.owed.plays).clear();
        self.keep();
    }

    /// Tells the server that this account is of no use any more, after all the rest.
    pub fn leave(&self, account: Account) {
        self.worker.run(move || {
            if let Err(error) = account.sign_out() {
                warn!(%error, "the server does not know that the listener left");
            }
        });
    }

    fn keep(&self) {
        let owed = Arc::clone(&self.owed);
        self.keeper.run(move || owed.keep());
    }
}

impl Play {
    fn key(&self) -> (String, Timestamp) {
        (self.song.clone(), self.since)
    }

    fn is(&self, (song, since): &(String, Timestamp)) -> bool {
        self.song == *song && self.since == *since
    }
}

impl Owed {
    /// Tells the server of these plays, if they are still owed.
    fn settle(&self, open: impl FnOnce() -> Arc<dyn Server>, plays: Vec<(String, Timestamp)>) {
        if plays.is_empty() {
            return;
        }
        let server = open();
        for key in plays {
            // Told since, or owed to a server that was left.
            let Some(play) = self.find(&key) else {
                continue;
            };
            let played = Moment::Played {
                since: play.since,
                start_is_known: play.start_is_known,
            };
            match server.tell_of(&play.song, played) {
                Ok(()) => self.settled(&key),
                Err(Error::Http(http::Error::Missing)) => {
                    warn!("the server has a song that was heard no more");
                    self.settled(&key);
                }
                Err(error) => {
                    warn!(%error, "the server is still owed what was heard");
                    self.put_last(&key);
                    return;
                }
            }
        }
    }

    fn find(&self, key: &(String, Timestamp)) -> Option<Play> {
        lock(&self.plays).iter().find(|play| play.is(key)).cloned()
    }

    fn know_start(&self, key: &(String, Timestamp)) {
        if let Some(play) = lock(&self.plays).iter_mut().find(|play| play.is(key)) {
            play.start_is_known = true;
        }
        self.keep();
    }

    fn settled(&self, key: &(String, Timestamp)) {
        lock(&self.plays).retain(|play| !play.is(key));
        self.keep();
    }

    /// The server may fail on this song alone: another comes first the next time.
    fn put_last(&self, key: &(String, Timestamp)) {
        let mut plays = lock(&self.plays);
        if let Some(index) = plays.iter().position(|play| play.is(key)) {
            plays[index..].rotate_left(1);
        }
        drop(plays);
        self.keep();
    }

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
    use crate::server::test::{Noting, song};
    use std::thread;

    const SINCE: Timestamp = Timestamp::UNIX_EPOCH;

    fn opened(server: &Arc<Noting>) -> impl FnOnce() -> Arc<dyn Server> + Send + 'static {
        let server = Arc::clone(server);
        move || server
    }

    fn played(song: &str, start_is_known: bool) -> (String, Moment) {
        let since = SINCE;
        let moment = Moment::Played {
            since,
            start_is_known,
        };
        (song.to_owned(), moment)
    }

    fn wait(teller: &Teller) {
        while !teller.worker.is_idle() {
            thread::yield_now();
        }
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

        server.fail_with(Some(|| http::Error::Starting));
        let teller = Teller::open(file.clone())?;
        teller.tell(&other, Heard::Started(SINCE));
        teller.tell(&other, Heard::Enough(SINCE));
        drop(teller);
        server.fail_with(None);
        let teller = Teller::open(file.clone())?;
        teller.settle(opened(&server));
        teller.settle(opened(&server));
        drop(teller);
        assert_eq!(server.take(), [played("other", false)]);
        Ok(())
    }

    #[test]
    fn a_server_that_was_left_is_owed_nothing() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let server = Arc::new(Noting::default());
        server.fail_with(Some(|| http::Error::Starting));
        let teller = Teller::open(directory.path().join("owed.json"))?;
        teller.tell(&song(&server, "one"), Heard::Enough(SINCE));
        teller.forget();
        teller.settle(opened(&server));
        drop(teller);
        server.fail_with(None);
        let teller = Teller::open(directory.path().join("owed.json"))?;
        teller.settle(opened(&server));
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
        let answers = lock(&server.failure);
        for song in [&one, &other] {
            teller.tell(song, Heard::Started(SINCE));
            teller.tell(song, Heard::Enough(SINCE));
        }
        while !teller.keeper.is_idle() {
            thread::yield_now();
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

    #[test]
    fn only_what_the_server_has_no_more_is_given_up() -> io::Result<()> {
        let failures: [(fn() -> http::Error, bool); 4] = [
            (|| http::Error::Missing, false),
            (|| http::Error::Refused, true),
            (|| http::Error::AnotherServer, true),
            (|| http::Error::Failed(ureq::Error::StatusCode(502)), true),
        ];
        for (failure, is_told_later) in failures {
            let directory = tempfile::tempdir()?;
            let server = Arc::new(Noting::default());
            let teller = Teller::open(directory.path().join("owed.json"))?;
            // The server took the start: it is not to count this song again, even
            // after another one started and the application closed.
            teller.tell(&song(&server, "one"), Heard::Started(SINCE));
            wait(&teller);
            server.take();
            server.fail_with(Some(failure));
            teller.tell(&song(&server, "one"), Heard::Enough(SINCE));
            teller.tell(&song(&server, "other"), Heard::Started(SINCE));
            drop(teller);
            server.fail_with(None);
            let teller = Teller::open(directory.path().join("owed.json"))?;
            teller.settle(opened(&server));
            drop(teller);
            let expected: &[_] = if is_told_later {
                &[played("one", true)]
            } else {
                &[]
            };
            assert_eq!(server.take(), expected);
        }
        Ok(())
    }
}
