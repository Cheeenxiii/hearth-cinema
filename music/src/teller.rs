//! Tells the server what the listener hears and puts in their list, and keeps for
//! later what it cannot be told now.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// What the server is still to be told of a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Debt {
    /// No other has it, as long as the application runs.
    #[serde(skip)]
    number: u64,
    song: String,
    what: What,
    /// The server took that this play started.
    #[serde(default)]
    start_is_known: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum What {
    PlayedSince(Timestamp),
    IsInList(bool),
}

/// All that the server is still to be told.
struct Owed {
    /// Never held for long.
    debts: Mutex<Vec<Debt>>,
    /// The number of the next one.
    next: AtomicU64,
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
        let debts: Option<Vec<Debt>> = files::read(&file).unwrap_or_else(|error| {
            warn!(%error, "what the server is owed is lost");
            None
        });
        let mut debts = debts.unwrap_or_default();
        for (debt, number) in debts.iter_mut().zip(0..) {
            debt.number = number;
        }
        Ok(Self {
            owed: Arc::new(Owed {
                next: AtomicU64::new(debts.len() as u64),
                debts: Mutex::new(debts),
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
                self.owe(&song, What::PlayedSince(since));
                let started = Arc::clone(&self.started);
                let owed = Arc::clone(&self.owed);
                self.worker.run(move || {
                    if *lock(&started) == Some((song.clone(), since)) {
                        owed.know_start(&song, since);
                    }
                });
                self.settle(move || server);
            }
        }
    }

    /// Tells a server that one of its songs is in the list of the listener, or not any
    /// more.
    pub fn put_in_list(
        &self,
        open: impl FnOnce() -> Arc<dyn Server> + Send + 'static,
        song: &str,
        is_in: bool,
    ) {
        let is_said = |debt: &Debt| debt.song == song && matches!(debt.what, What::IsInList(_));
        lock(&self.owed.debts).retain(|debt| !is_said(debt));
        self.owe(song, What::IsInList(is_in));
        self.settle(open);
    }

    /// The songs that the server is still to put in the list of the listener, or to
    /// take out, the last one last.
    pub fn listed(&self) -> Vec<(String, bool)> {
        let debts = lock(&self.owed.debts);
        let listed = debts.iter().filter_map(|debt| match debt.what {
            What::IsInList(is_in) => Some((debt.song.clone(), is_in)),
            What::PlayedSince(_) => None,
        });
        listed.collect()
    }

    fn owe(&self, song: &str, what: What) {
        let mut debts = lock(&self.owed.debts);
        debts.push(Debt {
            number: self.owed.next.fetch_add(1, Ordering::Relaxed),
            song: song.to_owned(),
            what,
            start_is_known: false,
        });
        let extra = debts.len().saturating_sub(MOST_OWED);
        debts.drain(..extra);
        drop(debts);
        self.keep();
    }

    /// Tells the server what it is owed so far.
    pub fn settle(&self, open: impl FnOnce() -> Arc<dyn Server> + Send + 'static) {
        let debts = lock(&self.owed.debts)
            .iter()
            .map(|debt| debt.number)
            .collect();
        let owed = Arc::clone(&self.owed);
        self.worker.run(move || owed.settle(open, debts));
    }

    /// What is owed is for a server that the listener left.
    pub fn forget(&self) {
        lock(&self.owed.debts).clear();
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

impl Owed {
    /// Tells the server of these, if they are still owed.
    fn settle(&self, open: impl FnOnce() -> Arc<dyn Server>, debts: Vec<u64>) {
        if debts.is_empty() {
            return;
        }
        let server = open();
        for number in debts {
            // Told since, or owed to a server that was left.
            let Some(debt) = self.find(number) else {
                continue;
            };
            let told = match debt.what {
                What::PlayedSince(since) => {
                    let start_is_known = debt.start_is_known;
                    let played = Moment::Played {
                        since,
                        start_is_known,
                    };
                    server.tell_of(&debt.song, played)
                }
                What::IsInList(is_in) => server.put_in_list(&debt.song, is_in),
            };
            match told {
                Ok(()) => self.settled(number),
                Err(Error::Http(http::Error::Missing)) => {
                    warn!("the server has no more a song that it was to be told of");
                    self.settled(number);
                }
                Err(error) => {
                    warn!(%error, "the server is still owed what it was to be told");
                    self.put_last(number);
                    return;
                }
            }
        }
    }

    fn find(&self, number: u64) -> Option<Debt> {
        lock(&self.debts)
            .iter()
            .find(|debt| debt.number == number)
            .cloned()
    }

    fn know_start(&self, song: &str, since: Timestamp) {
        let play = What::PlayedSince(since);
        let is_it = |debt: &&mut Debt| debt.song == song && debt.what == play;
        if let Some(debt) = lock(&self.debts).iter_mut().find(is_it) {
            debt.start_is_known = true;
        }
        self.keep();
    }

    fn settled(&self, number: u64) {
        lock(&self.debts).retain(|debt| debt.number != number);
        self.keep();
    }

    /// The server may fail on this song alone: another comes first the next time.
    fn put_last(&self, number: u64) {
        let mut debts = lock(&self.debts);
        if let Some(index) = debts.iter().position(|debt| debt.number == number) {
            debts[index..].rotate_left(1);
        }
        drop(debts);
        self.keep();
    }

    fn keep(&self) {
        let file = lock(&self.file);
        let debts = lock(&self.debts).clone();
        if let Err(error) = files::keep(&file, &debts) {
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
        let owed: Option<Vec<Debt>> = files::read(&file)?;
        assert_eq!(owed.map(|debts| debts.len()), Some(2));
        drop(answers);
        drop(teller);
        let expected = ["one", "other"].map(|song| {
            let started = (song.to_owned(), Moment::Started);
            [started, played(song, true)]
        });
        assert_eq!(server.take(), expected.concat());
        assert_eq!(files::read::<Vec<Debt>>(&file)?, Some(Vec::new()));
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

    #[test]
    fn a_song_put_in_the_list_while_the_server_is_away_is_there_later() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("owed.json");
        let server = Arc::new(Noting::default());
        server.fail_with(Some(|| http::Error::Starting));
        let teller = Teller::open(file.clone())?;
        for (song, is_in) in [("one", true), ("other", true), ("one", false)] {
            teller.put_in_list(opened(&server), song, is_in);
        }
        drop(teller);
        server.fail_with(None);
        let teller = Teller::open(file)?;
        let listed = [("other", true), ("one", false)];
        let listed = listed.map(|(song, is_in)| (song.to_owned(), is_in));
        let mut owed = teller.listed();
        owed.sort_by_key(|(_, is_in)| !is_in);
        assert_eq!(owed, listed);
        teller.settle(opened(&server));
        wait(&teller);
        assert!(teller.listed().is_empty());
        let mut told = server.take_listed();
        told.sort_by_key(|(_, is_in)| !is_in);
        assert_eq!(told, listed);
        Ok(())
    }

    #[test]
    fn what_one_listener_asked_for_is_not_told_as_another() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let (before, now) = (Arc::new(Noting::default()), Arc::new(Noting::default()));
        let teller = Teller::open(directory.path().join("owed.json"))?;
        let answers = lock(&before.failure);
        teller.put_in_list(opened(&before), "first", true);
        teller.put_in_list(opened(&before), "one", true);
        teller.forget();
        teller.put_in_list(opened(&now), "one", true);
        drop(answers);
        drop(teller);
        let one = ("one".to_owned(), true);
        assert!(!before.take_listed().contains(&one));
        assert_eq!(now.take_listed(), [one]);
        Ok(())
    }
}
