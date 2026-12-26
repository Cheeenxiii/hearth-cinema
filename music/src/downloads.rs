//! The songs copied from the server, to listen to them without it.
//!
//! Each has a directory of its own. It is copied a part at a time, so that a copy
//! goes on where it was after the server, the network or the application has gone
//! away.

mod copier;
mod place;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use hearth_kit::copying::Original;
use hearth_kit::files;
use hearth_kit::worker::Worker;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::library::Song;
use crate::lyrics::Lyrics;
use crate::records::Listing;
use crate::server::Server;
use crate::server::account::Account;
use copier::Copier;
use place::Place;

/// What is known of a song that is copied, kept beside its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct About {
    song: Song,
    asked: Timestamp,
    /// Among those that were asked for with it.
    rank: usize,
    #[serde(flatten)]
    original: Original,
    /// All but the song is here.
    is_ready: bool,
    /// The name of its file, which several songs can share.
    cover: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// For its turn, or for the server.
    Waiting,
    /// The part that is here, from 0 to 1.
    Copying(f64),
    Done,
    /// The disk has no room for it.
    NoRoom,
    /// The server does not let this account copy it.
    Refused,
    /// The server has it no more.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Pending,
    Done,
    Gone,
}

#[derive(Debug, Clone)]
struct Download {
    about: About,
    stage: Stage,
    /// In bytes.
    received: u64,
    /// Since the copy last started.
    has_progressed: bool,
}

impl Download {
    fn new(about: About, stage: Stage) -> Self {
        Self {
            about,
            stage,
            received: 0,
            has_progressed: false,
        }
    }
}

/// A song to play without the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub file: PathBuf,
    words: PathBuf,
}

impl Copy {
    pub fn lyrics(&self) -> io::Result<Option<Lyrics>> {
        files::read(&self.words)
    }
}

/// Something to do on the disk, before anything else is copied.
enum Chore {
    /// Finds the downloads.
    Read,
    /// Remembers these.
    Note(Vec<About>),
    /// Removes the files of these songs.
    Remove(HashSet<String>),
    KeepPlaylists(Vec<Listing>),
}

struct Listener {
    place: Place,
    server: Arc<dyn Server>,
}

#[derive(Default)]
struct State {
    /// Whose downloads these are.
    listener: Option<Listener>,
    /// By the identifiers of their songs.
    downloads: HashMap<String, Download>,
    /// Those that are still to be copied, the next one first.
    waiting: VecDeque<String>,
    /// In their order, each for the listener who has this place.
    chores: VecDeque<(Place, Chore)>,
    /// The song that is being copied.
    current: Option<String>,
    /// Nothing is copied until some room is made.
    lacks_room: bool,
    /// The server does not let this account in: nothing is copied until another takes
    /// its place.
    is_refused: bool,
    /// The last attempt failed: the next one is not before.
    rest_until: Option<Instant>,
    /// Grows each time that other songs are whole.
    edition: u64,
    is_closed: bool,
}

#[derive(Default)]
struct Shared {
    /// Has a directory for each listener.
    directory: PathBuf,
    state: Mutex<State>,
    /// There may be something to do.
    changed: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state, and wakes the copier.
    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        self.changed.notify_all();
    }
}

/// What is here, for all those who play it or show it.
#[derive(Clone, Default)]
pub struct Copies(Arc<Shared>);

impl Copies {
    /// `None` until the song is whole.
    pub fn of(&self, song: &str) -> Option<Copy> {
        let state = self.0.state();
        state
            .downloads
            .get(song)
            .filter(|it| it.stage == Stage::Done)?;
        let directory = state.listener.as_ref()?.place.song(song);
        Some(Copy {
            file: directory.join(place::SONG),
            words: directory.join(place::WORDS),
        })
    }

    /// The file of the [cover](Song::cover) with this name.
    pub fn cover(&self, name: &str) -> Option<PathBuf> {
        let state = self.0.state();
        let file = state.cover(name)?;
        Some(state.listener.as_ref()?.place.cover(file))
    }

    /// How far these songs are, together; `None` unless all were asked for.
    pub fn progress<'a>(&self, songs: impl IntoIterator<Item = &'a str>) -> Option<Progress> {
        let state = self.0.state();
        let (mut count, mut here) = (0.0, 0.0);
        let mut is_whole = true;
        let mut is_gone = true;
        for song in songs {
            let download = state.downloads.get(song)?;
            count += 1.0;
            here += state.part_of(download);
            is_whole &= download.stage == Stage::Done;
            is_gone &= download.stage != Stage::Pending;
        }
        Some(match () {
            () if count == 0.0 => return None,
            () if is_whole => Progress::Done,
            () if is_gone => Progress::Gone,
            () if state.lacks_room => Progress::NoRoom,
            () if state.is_refused => Progress::Refused,
            () if here == 0.0 => Progress::Waiting,
            () => Progress::Copying(here / count),
        })
    }

    /// Those of this listener that are whole, the last asked for first.
    pub fn songs(&self, account: &Account) -> Vec<Song> {
        self.whole(account, Clone::clone)
    }

    /// The identifiers of [`Self::songs`].
    pub fn ids(&self, account: &Account) -> Vec<String> {
        self.whole(account, |song| song.id.clone())
    }

    fn whole<T>(&self, account: &Account, read: impl Fn(&Song) -> T) -> Vec<T> {
        let state = self.0.state();
        if !state.is_at(&self.place_of(account)) {
            return Vec::new();
        }
        let done = state.downloads.values();
        let mut done: Vec<_> = done
            .filter(|it| it.stage == Stage::Done)
            .map(|it| &it.about)
            .collect();
        done.sort_by_key(|about| (Reverse(about.asked), about.rank));
        done.into_iter().map(|about| read(&about.song)).collect()
    }

    /// Changes each time that [`Self::songs`] does.
    pub fn edition(&self) -> u64 {
        self.0.state().edition
    }

    /// Those that the server gave, to have them without it.
    pub fn keep_playlists(&self, account: &Account, playlists: Vec<Listing>) {
        let place = self.place_of(account);
        let chore = Chore::KeepPlaylists(playlists);
        self.0
            .change(|state| state.chores.push_back((place, chore)));
    }

    /// The last that the server gave to this listener.
    pub fn playlists(&self, account: &Account) -> Vec<Listing> {
        let kept = files::read(&self.place_of(account).playlists());
        let kept = kept.unwrap_or_else(|error| {
            warn!(%error, "the playlists that were kept are not read");
            None
        });
        kept.unwrap_or_default()
    }

    fn place_of(&self, account: &Account) -> Place {
        Place::new(&self.0.directory, &account.listener())
    }
}

pub struct Downloads {
    copies: Copies,
    /// Alone to change what is on the disk. Dropped, it waits for the chores.
    _copier: Worker,
}

impl Downloads {
    /// Calls `report`, from another thread, when what is told here has changed.
    pub fn new(directory: PathBuf, report: impl Fn() + Send + 'static) -> io::Result<Self> {
        let copies = Copies(Arc::new(Shared {
            directory,
            ..Shared::default()
        }));
        let copier = Copier {
            shared: Arc::clone(&copies.0),
            report: Box::new(report),
        };
        let worker = Worker::new("copier")?;
        worker.run(move || copier.work());
        Ok(Self {
            copies,
            _copier: worker,
        })
    }

    pub fn copies(&self) -> &Copies {
        &self.copies
    }

    /// Tells of the downloads of this listener, once they are read, and goes on with
    /// those that are not whole.
    pub fn be(&self, account: Option<&Account>) {
        let listener = account.map(|account| Listener {
            place: self.copies.place_of(account),
            server: account.open(),
        });
        self.copies.0.change(|state| {
            state.downloads.clear();
            state.waiting.clear();
            state.lacks_room = false;
            state.is_refused = false;
            state.rest_until = None;
            state.edition += 1;
            state.listener = listener;
            state.ask(Chore::Read);
        });
    }

    /// Copies these songs, in this order.
    pub fn add(&self, songs: Vec<Song>) {
        let asked = Timestamp::now();
        self.copies.0.change(|state| {
            if state.listener.is_none() {
                return;
            }
            let mut added = Vec::new();
            for (rank, song) in songs.into_iter().enumerate() {
                let id = song.id.clone();
                if state.downloads.contains_key(&id) {
                    continue;
                }
                let about = About {
                    song,
                    asked,
                    rank,
                    original: Original::default(),
                    is_ready: false,
                    cover: None,
                };
                added.push(about.clone());
                state.waiting.push_back(id.clone());
                let download = Download::new(about, Stage::Pending);
                state.downloads.insert(id, download);
            }
            // The listener may have made some room, or know that the server is back.
            state.lacks_room = false;
            state.rest_until = None;
            state.ask(Chore::Note(added));
        });
    }

    pub fn remove(&self, songs: HashSet<String>) {
        self.copies.0.change(|state| {
            state.downloads.retain(|id, _| !songs.contains(id));
            state.waiting.retain(|id| !songs.contains(id));
            state.edition += 1;
            state.ask(Chore::Remove(songs));
        });
    }

    /// The server is back.
    pub fn resume(&self) {
        self.copies.0.change(|state| state.rest_until = None);
    }
}

impl Drop for Downloads {
    fn drop(&mut self) {
        self.copies.0.change(|state| state.is_closed = true);
    }
}

impl State {
    /// Has this done for the listener.
    fn ask(&mut self, chore: Chore) {
        if let Some(listener) = &self.listener {
            self.chores.push_back((listener.place.clone(), chore));
        }
    }

    fn is_at(&self, place: &Place) -> bool {
        self.listener.as_ref().is_some_and(|it| it.place == *place)
    }

    fn is_to_remove(&self, place: &Place, song: &str) -> bool {
        self.chores.iter().any(|(of, chore)| {
            of == place && matches!(chore, Chore::Remove(songs) if songs.contains(song))
        })
    }

    /// The one that a copy is for: it may have been asked for again since.
    fn same(&mut self, about: &About) -> Option<&mut Download> {
        let download = self.downloads.get_mut(&about.song.id)?;
        Some(download).filter(|it| it.about.asked == about.asked)
    }

    fn cover(&self, name: &str) -> Option<&str> {
        let mut abouts = self.downloads.values().map(|it| &it.about);
        let has_it =
            |about: &&About| about.cover.is_some() && about.song.cover.as_deref() == Some(name);
        abouts.find(has_it)?.cover.as_deref()
    }

    /// How much of a song is here, from 0 to 1.
    fn part_of(&self, download: &Download) -> f64 {
        let is_current = self.current.as_ref() == Some(&download.about.song.id);
        match (download.stage, download.about.original.size) {
            (Stage::Done, _) => 1.0,
            (Stage::Pending, Some(size)) if is_current => {
                download.received as f64 / size.max(1) as f64
            }
            _ => 0.0,
        }
    }
}
