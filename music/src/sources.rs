//! The threads that read what the listener has, on the drives and on their server.

use hearth_kit::covers::{AccountCovers, Covers};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{io, thread};

use hearth_kit::mounts::Mounts;
use hearth_kit::worker::Worker;
use tracing::{error, warn};

use crate::downloads::Copies;
use crate::linking::Trouble;
use crate::records::{Listing, Records, Shelf};
use crate::server::Server;
use crate::server::account::Account;
use crate::track::{Source, Track};

/// The listener of a server, the server, and its covers where they are kept.
type Linked = (Account, Arc<dyn Server>, Option<Arc<AccountCovers>>);

/// What the device keeps of the servers.
pub struct Kept {
    pub copies: Copies,
    /// `None` where no cover can be kept.
    pub covers: Option<Arc<Covers>>,
}

/// Where the music is, beside the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Directories(Vec<PathBuf>),
    /// Those that are plugged in, as they come and go.
    Drives,
}

/// What the threads tell.
pub enum Told {
    /// All that the listener has now.
    Records {
        records: Box<Records>,
        /// The server is still to give its music.
        awaits_server: bool,
    },
    /// Whether there are drives, which may be closed to the application. Before what
    /// is on them.
    Drives { are_plugged: bool },
    /// Why the server does not give its music; `None` once it does.
    Server(Option<Trouble>),
}

type Tell = Arc<dyn Fn(Told) + Send + Sync>;

/// What each place has, as far as it is read.
#[derive(Default)]
struct Shelves {
    drives: Option<Shelf>,
    server: Shelf,
    /// The listener of the server.
    linked: Option<Linked>,
    /// What the listener put in their list, or took out, since it was read. The last
    /// comes last.
    listed: Vec<(String, bool)>,
    /// The songs of the drives that they put there.
    list: Vec<String>,
    awaits_server: bool,
}

impl Shelves {
    /// The songs that were copied, and that the server does not give. Those that were
    /// there stay the same.
    fn kept(&self, copies: &Copies) -> Vec<Track> {
        let Some((account, server, covers)) = &self.linked else {
            return Vec::new();
        };
        let given = self.server.tracks.iter().map(|it| &*it.song().id);
        let given: HashSet<_> = given.collect();
        let songs = copies.songs(account).into_iter();
        let songs = songs.filter(|song| !given.contains(&*song.id));
        let kept = songs.map(|song| {
            let mut before = self.server.kept.iter();
            let same = before.find(|it| it.song().id == song.id).cloned();
            same.unwrap_or_else(|| {
                let covers = covers.clone();
                let source = Source::Server(Arc::clone(server), copies.clone(), covers);
                Track::new(song, source)
            })
        });
        kept.collect()
    }
}

/// The threads end with the application.
pub struct Sources {
    shared: Shared,
    retry_after: Duration,
    /// Makes the records again after the listener changes them.
    worker: Worker,
}

impl Sources {
    /// A server that does not answer is asked again after `retry_after`. It is still
    /// to be told that some songs are `listed`, or not any more. `list` has those of
    /// the drives.
    pub fn open(
        place: Place,
        account: Option<Account>,
        listed: Vec<(String, bool)>,
        list: Vec<String>,
        kept: Kept,
        retry_after: Duration,
        tell: Tell,
    ) -> io::Result<Self> {
        let shared = Shared {
            shelves: Arc::new(Mutex::new(Shelves {
                awaits_server: account.is_some(),
                list,
                ..Shelves::default()
            })),
            turn: Arc::default(),
            copies: kept.copies,
            covers: kept.covers,
            tell,
        };
        let sources = Self {
            shared: shared.clone(),
            retry_after,
            worker: Worker::new("records")?,
        };
        if account.is_some() {
            sources.link(account, listed)?;
        }
        look_in(place, shared)?;
        Ok(sources)
    }

    /// Reads the server as this listener, in place of the one before. It is still to be
    /// told that some songs are `listed`, or not any more.
    pub fn link(&self, account: Option<Account>, listed: Vec<(String, bool)>) -> io::Result<()> {
        let shared = self.shared.clone();
        let retry_after = self.retry_after;
        let turn = shared.turn.fetch_add(1, Ordering::SeqCst) + 1;
        // The one before may be stuck on a server that does not answer.
        thread::Builder::new()
            .name("server".to_owned())
            .spawn(move || follow_server(&shared, turn, account.as_ref(), listed, retry_after))?;
        Ok(())
    }

    /// Shows songs of the server in the list of the listener, or not any more.
    pub fn put_in_list(&self, songs: Vec<String>, is_in: bool) {
        let shared = self.shared.clone();
        let turn = shared.turn.load(Ordering::SeqCst);
        self.worker
            .run(move || shared.put_in_list(turn, songs, is_in));
    }

    /// Shows the songs that were copied since, or not those that were removed.
    pub fn follow_copies(&self) {
        let shared = self.shared.clone();
        self.worker.run(move || shared.follow_copies());
    }

    /// Shows these songs of the drives in the list of the listener, in place of those
    /// that were there.
    pub fn show_list(&self, list: Vec<String>) {
        let shared = self.shared.clone();
        self.worker
            .run(move || shared.change(|shelves| shelves.list = list));
    }
}

#[derive(Clone)]
struct Shared {
    shelves: Arc<Mutex<Shelves>>,
    /// Grows each time that a listener takes the place of the one before.
    turn: Arc<AtomicU64>,
    copies: Copies,
    covers: Option<Arc<Covers>>,
    tell: Tell,
}

impl Shared {
    /// Tells of all that there is, after this change.
    fn change(&self, change: impl FnOnce(&mut Shelves)) {
        self.change_in(&mut self.lock(), change);
    }

    /// The same, about what the server gives, unless another listener has taken their
    /// turn.
    fn change_server(&self, turn: u64, change: impl FnOnce(&mut Shelves)) {
        let mut shelves = self.lock();
        if self.is_current(turn) {
            (self.tell)(Told::Server(None));
            self.change_in(&mut shelves, change);
        }
    }

    /// Shows what was kept of the server, until it answers. It is still to be told of
    /// what is `listed`.
    fn put_listener(&self, turn: u64, linked: Option<Linked>, listed: Vec<(String, bool)>) {
        let mut playlists = linked
            .as_ref()
            .map_or_else(Vec::new, |(account, ..)| self.copies.playlists(account));
        put_all_in_list(&mut playlists, &listed);
        self.change_server(turn, |shelves| {
            shelves.awaits_server = linked.is_some();
            shelves.linked = linked;
            shelves.listed = listed;
            shelves.server = Shelf {
                playlists,
                ..Shelf::default()
            };
            shelves.server.kept = shelves.kept(&self.copies);
        });
    }

    fn put_songs(&self, turn: u64, server: Shelf) {
        self.change_server(turn, |shelves| {
            let before = std::mem::replace(&mut shelves.server, server);
            shelves.server.playlists = before.playlists;
            shelves.server.kept = shelves.kept(&self.copies);
            shelves.awaits_server = false;
        });
    }

    /// They come after the songs, which the listener waits for.
    fn put_playlists(&self, turn: u64, mut playlists: Vec<Listing>) {
        let mut shelves = self.lock();
        put_all_in_list(&mut playlists, &shelves.listed);
        if self.is_current(turn) && shelves.server.playlists != playlists {
            self.change_in(&mut shelves, |shelves| shelves.server.playlists = playlists);
            self.keep_playlists(&shelves);
        }
    }

    /// Remembers them, to have them without the server.
    fn keep_playlists(&self, shelves: &Shelves) {
        if let Some((account, ..)) = &shelves.linked {
            let playlists = shelves.server.playlists.clone();
            self.copies.keep_playlists(account, playlists);
        }
    }

    fn follow_copies(&self) {
        let mut shelves = self.lock();
        let kept = shelves.kept(&self.copies);
        if shelves.server.kept != kept {
            self.change_in(&mut shelves, |shelves| shelves.server.kept = kept);
        }
    }

    fn put_in_list(&self, turn: u64, songs: Vec<String>, is_in: bool) {
        let mut shelves = self.lock();
        if self.is_current(turn) {
            self.change_in(&mut shelves, |shelves| {
                for song in songs {
                    Listing::put_in_list(&mut shelves.server.playlists, &song, is_in);
                    shelves.listed.retain(|(it, _)| *it != song);
                    shelves.listed.push((song, is_in));
                }
            });
            self.keep_playlists(&shelves);
        }
    }

    /// The server does not give anything for now.
    fn give_up(&self, turn: u64, trouble: Trouble) {
        let mut shelves = self.lock();
        if !self.is_current(turn) {
            return;
        }
        (self.tell)(Told::Server(Some(trouble)));
        if shelves.awaits_server {
            self.change_in(&mut shelves, |shelves| shelves.awaits_server = false);
        }
    }

    fn is_current(&self, turn: u64) -> bool {
        self.turn.load(Ordering::SeqCst) == turn
    }

    fn lock(&self) -> MutexGuard<'_, Shelves> {
        self.shelves.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Under the lock, so that what is told last is what there is.
    fn change_in(&self, shelves: &mut Shelves, change: impl FnOnce(&mut Shelves)) {
        change(shelves);
        // The server may answer before the drives are read, which takes less time.
        if let Some(drives) = &shelves.drives {
            (self.tell)(Told::Records {
                records: Box::new(Records::join(drives, &shelves.server, &shelves.list)),
                awaits_server: shelves.awaits_server,
            });
        }
    }

    fn put_drives(&self, directories: &[PathBuf]) {
        let drives = Shelf::of_directories(directories);
        self.change(|shelves| shelves.drives = Some(drives));
    }
}

fn put_all_in_list(playlists: &mut Vec<Listing>, listed: &[(String, bool)]) {
    for (song, is_in) in listed {
        Listing::put_in_list(playlists, song, *is_in);
    }
}

/// Reads what is there, and again each time that a drive comes or goes.
fn look_in(place: Place, shared: Shared) -> io::Result<()> {
    let library = thread::Builder::new().name("library".to_owned());
    match place {
        Place::Directories(directories) => {
            library.spawn(move || shared.put_drives(&directories))?
        }
        Place::Drives => {
            let mut mounts = Mounts::open()?;
            library.spawn(move || {
                loop {
                    let drives = mounts.drives();
                    (shared.tell)(Told::Drives {
                        are_plugged: !drives.is_empty(),
                    });
                    shared.put_drives(&drives);
                    if let Err(error) = mounts.wait() {
                        error!(%error, "the drives are not followed any more");
                        return;
                    }
                }
            })?
        }
    };
    Ok(())
}

/// Reads the server, until it gives its music or another listener takes their turn.
fn follow_server(
    shared: &Shared,
    turn: u64,
    account: Option<&Account>,
    listed: Vec<(String, bool)>,
    retry_after: Duration,
) {
    let linked = account.map(|account| {
        let covers = shared.covers.as_ref();
        let covers = covers.map(|covers| covers.of(&account.listener()));
        (account.clone(), account.open(), covers)
    });
    shared.put_listener(turn, linked.clone(), listed);
    let Some((_, server, covers)) = linked else {
        return;
    };
    while shared.is_current(turn) {
        let error = match Shelf::of_server(&server, &shared.copies, covers.as_ref()) {
            Ok(shelf) => {
                shared.put_songs(turn, shelf);
                return follow_playlists(shared, turn, &*server, retry_after);
            }
            Err(error) => error,
        };
        warn!(%error, "the server does not give its music");
        let trouble = Trouble::from(&error);
        shared.give_up(turn, trouble);
        // To insist would look like an attack.
        if trouble.is_of_account() {
            return;
        }
        thread::sleep(retry_after);
    }
}

/// Reads them until the server gives them. Its songs can be played meanwhile.
fn follow_playlists(shared: &Shared, turn: u64, server: &dyn Server, retry_after: Duration) {
    while shared.is_current(turn) {
        match Listing::all_of_server(server, || shared.is_current(turn)) {
            Ok(playlists) => return shared.put_playlists(turn, playlists),
            Err(error) => warn!(%error, "the server does not give its playlists"),
        }
        thread::sleep(retry_after);
    }
}
