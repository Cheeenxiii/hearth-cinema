//! The threads that read what the listener has, on the drives and on their server.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{io, thread};

use hearth_kit::mounts::Mounts;
use tracing::{error, warn};

use crate::linking::Trouble;
use crate::records::{Records, Shelf};
use crate::server::account::Account;

/// How long a server that does not answer is left alone.
const RETRY_AFTER: Duration = Duration::from_secs(30);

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
    /// Who reads the server from now on.
    accounts: Sender<Option<Account>>,
}

impl Sources {
    pub fn open(place: Place, account: Option<Account>, tell: Tell) -> io::Result<Self> {
        let shared = Shared {
            shelves: Arc::new(Mutex::new(Shelves {
                awaits_server: account.is_some(),
                ..Shelves::default()
            })),
            tell,
        };
        let (accounts, given) = mpsc::channel();
        let sources = Self { accounts };
        sources.link(account);
        let server = shared.clone();
        thread::Builder::new()
            .name("server".to_owned())
            .spawn(move || follow_server(&given, &server))?;
        look_in(place, shared)?;
        Ok(sources)
    }

    /// Reads the server as this listener, in place of the one before.
    pub fn link(&self, account: Option<Account>) {
        if self.accounts.send(account).is_err() {
            error!("the server is not followed any more");
        }
    }
}

#[derive(Clone)]
struct Shared {
    shelves: Arc<Mutex<Shelves>>,
    tell: Tell,
}

impl Shared {
    /// Tells of all that there is, after this change.
    fn change(&self, change: impl FnOnce(&mut Shelves)) {
        let mut shelves = self.shelves.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut shelves);
        // The server may answer before the drives are read, and soon after.
        if let Some(drives) = &shelves.drives {
            // Under the lock: what is told last is what there is.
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

    /// The listener does not wait for the server any more.
    fn give_up(&self) {
        self.change(|shelves| shelves.awaits_server = false);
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

fn follow_server(accounts: &Receiver<Option<Account>>, shared: &Shared) {
    let mut next = accounts.recv().ok();
    while let Some(account) = next {
        shared.change(|shelves| {
            shelves.server = Shelf::default();
            shelves.awaits_server = account.is_some();
        });
        next = match account {
            Some(account) => read_as(&account, accounts, shared),
            None => accounts.recv().ok(),
        };
    }
}

/// Reads the server, and gives who comes after this listener, once they do. `None`
/// when the application ends.
fn read_as(
    account: &Account,
    accounts: &Receiver<Option<Account>>,
    shared: &Shared,
) -> Option<Option<Account>> {
    let server = account.open();
    loop {
        let read = Shelf::of_server(&server);
        match accounts.try_recv() {
            Ok(newer) => return Some(newer),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        let trouble = match read {
            Ok(shelf) => {
                (shared.tell)(Told::Server(None));
                shared.change(|shelves| {
                    shelves.server = shelf;
                    shelves.awaits_server = false;
                });
                return accounts.recv().ok();
            }
            Err(error) => {
                warn!(%error, "the server does not give its music");
                Trouble::from(&error)
            }
        };
        (shared.tell)(Told::Server(Some(trouble)));
        shared.give_up();
        // To insist would look like an attack.
        if trouble == Trouble::Refused {
            return accounts.recv().ok();
        }
        match accounts.recv_timeout(RETRY_AFTER) {
            Ok(newer) => return Some(newer),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}
