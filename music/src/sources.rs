//! The threads that read what the listener has, on the drives and on their server.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{io, thread};

use hearth_kit::mounts::Mounts;
use tracing::{error, warn};

use crate::linking::Trouble;
use crate::records::{Records, Shelf};
use crate::server::account::Account;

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
    /// Why the server does not give its music; `None` once it does.
    Server(Option<Trouble>),
}

type Tell = Arc<dyn Fn(Told) + Send + Sync>;

/// What each place has, as far as it is read.
#[derive(Default)]
struct Shelves {
    drives: Option<Shelf>,
    server: Shelf,
    awaits_server: bool,
}

/// The threads end with the application.
pub struct Sources {
    shared: Shared,
    retry_after: Duration,
}

impl Sources {
    /// A server that does not answer is asked again after `retry_after`.
    pub fn open(
        place: Place,
        account: Option<Account>,
        retry_after: Duration,
        tell: Tell,
    ) -> io::Result<Self> {
        let shared = Shared {
            shelves: Arc::new(Mutex::new(Shelves {
                awaits_server: account.is_some(),
                ..Shelves::default()
            })),
            turn: Arc::default(),
            tell,
        };
        let sources = Self {
            shared: shared.clone(),
            retry_after,
        };
        if account.is_some() {
            sources.link(account)?;
        }
        look_in(place, shared)?;
        Ok(sources)
    }

    /// Reads the server as this listener, in place of the one before.
    pub fn link(&self, account: Option<Account>) -> io::Result<()> {
        let shared = self.shared.clone();
        let retry_after = self.retry_after;
        let turn = shared.turn.fetch_add(1, Ordering::SeqCst) + 1;
        // The one before may be stuck on a server that does not answer.
        thread::Builder::new()
            .name("server".to_owned())
            .spawn(move || follow_server(&shared, turn, account.as_ref(), retry_after))?;
        Ok(())
    }
}

#[derive(Clone)]
struct Shared {
    shelves: Arc<Mutex<Shelves>>,
    /// Grows each time that a listener takes the place of the one before.
    turn: Arc<AtomicU64>,
    tell: Tell,
}

impl Shared {
    /// Tells of all that there is, after this change.
    fn change(&self, change: impl FnOnce(&mut Shelves)) {
        self.change_in(&mut self.lock(), change);
    }

    /// The same, about what the server gives, unless another listener has taken their
    /// turn.
    fn change_server(&self, turn: u64, server: Shelf, awaits_server: bool) -> bool {
        let mut shelves = self.lock();
        let is_current = self.is_current(turn);
        if is_current {
            (self.tell)(Told::Server(None));
            self.change_in(&mut shelves, |shelves| {
                shelves.server = server;
                shelves.awaits_server = awaits_server;
            });
        }
        is_current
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
                records: Box::new(Records::join(drives, &shelves.server)),
                awaits_server: shelves.awaits_server,
            });
        }
    }

    fn put_drives(&self, directories: &[PathBuf]) {
        let drives = Shelf::of_directories(directories);
        self.change(|shelves| shelves.drives = Some(drives));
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
                    shared.put_drives(&mounts.drives());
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
fn follow_server(shared: &Shared, turn: u64, account: Option<&Account>, retry_after: Duration) {
    let is_current = shared.change_server(turn, Shelf::default(), account.is_some());
    let Some(server) = account.filter(|_| is_current).map(Account::open) else {
        return;
    };
    while shared.is_current(turn) {
        let error = match Shelf::of_server(&server) {
            Ok(shelf) => {
                shared.change_server(turn, shelf, false);
                return;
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
