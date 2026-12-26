//! The shelves that are there: that of the drives, and those of the servers that
//! are linked.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hearth_kit::covers::{AccountCovers, Covers};
use hearth_kit::servers::Account as _;
use tracing::warn;

use crate::backed::Backed;
use crate::copies::{Copies, Store};
use crate::drive::Drives;
use crate::server::{self, Account, Kind, Places};
use crate::shelf::{Cover, Error, Key, Result, Series, Shelf, ShelfId};
use crate::state::DRIVES;

pub struct Shelves {
    drives: Arc<Drives>,
    store: Store,
    /// Where the reader is in the books of the servers that cannot be told.
    places: Places,
    /// Where the covers of the servers are kept, if they are.
    covers: Option<Arc<Covers>>,
    linked: Mutex<Linked>,
}

struct Linked {
    servers: Vec<Server>,
    /// What was given to one server never stands for another.
    next: ShelfId,
}

struct Server {
    id: ShelfId,
    kind: Kind,
    /// That of its account.
    owner: String,
    shelf: Arc<dyn Shelf>,
    copies: Option<Kept>,
    covers: Option<Arc<AccountCovers>>,
}

/// What is kept of a server on this device.
struct Kept {
    copies: Arc<Copies>,
    /// Where they come from. It is not the shelf that the reader reads from: each
    /// closes its own books.
    from: Arc<dyn Shelf>,
}

impl Server {
    /// Nothing that still holds the copies writes there any more.
    fn close(self) {
        self.shelf.retire();
        if let Some(kept) = self.copies {
            kept.copies.close();
            kept.from.retire();
        }
    }
}

impl Linked {
    fn server(&self, id: ShelfId) -> Option<&Server> {
        self.servers.iter().find(|server| server.id == id)
    }
}

impl Shelves {
    pub fn new(drives: Arc<Drives>, store: Store, places: Places) -> Self {
        Self {
            drives,
            store,
            places,
            covers: None,
            linked: Mutex::new(Linked {
                servers: Vec::new(),
                next: DRIVES + 1,
            }),
        }
    }

    /// Keeps the covers of the servers that are linked from now on.
    pub fn keeping(self, covers: Option<Arc<Covers>>) -> Self {
        Self { covers, ..self }
    }

    fn linked(&self) -> MutexGuard<'_, Linked> {
        self.linked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds the server of this account, in the place of the one that the same account
    /// had before.
    pub fn link(&self, account: &Account) -> io::Result<ShelfId> {
        let owner = account.owner();
        // Before the lock: it may wait for a cover that is being written.
        let covers = self.covers.as_ref().map(|covers| covers.of(&owner));
        let mut linked = self.linked();
        let id = linked.next;
        linked.next += 1;
        let open = || server::open(account, id, &self.places);
        let (mut shelf, from) = (open()?, open()?);
        let before = linked.servers.iter().position(|it| it.owner == owner);
        if let Some(before) = before {
            linked.servers.remove(before).close();
        }
        let copies = match self.store.open(&owner, id) {
            Ok(copies) => {
                let copies = Arc::new(copies);
                shelf = Arc::new(Backed::new(shelf, Arc::clone(&copies)));
                Some(Kept { copies, from })
            }
            // The server can be read without them.
            Err(error) => {
                warn!(%error, "no book can be kept on this device");
                None
            }
        };
        linked.servers.push(Server {
            id,
            kind: account.kind,
            owner,
            shelf,
            copies,
            covers,
        });
        Ok(id)
    }

    /// The servers.
    pub fn servers(&self) -> Vec<ShelfId> {
        self.linked().servers.iter().map(|it| it.id).collect()
    }

    /// The server that this account is signed in to.
    pub fn of_owner(&self, owner: &str) -> Option<ShelfId> {
        let linked = self.linked();
        let mut servers = linked.servers.iter();
        Some(servers.find(|server| server.owner == owner)?.id)
    }

    /// The account that is signed in to this server.
    pub fn owner(&self, id: ShelfId) -> Option<String> {
        Some(self.linked().server(id)?.owner.clone())
    }

    /// Stops the copy of a book that is not wanted any more.
    pub fn stop_unwanted(&self, id: ShelfId) {
        if let Some((from, copies)) = self.copied(id)
            && let Some(book) = copies.under_way()
            && !copies.wants(&book)
        {
            from.close(&book);
        }
    }

    /// The series of a shelf that have these words, and what is wrong with it when
    /// it does not answer.
    pub fn search(&self, id: ShelfId, words: &str) -> (Vec<Series>, Option<Error>) {
        match self.of(id).and_then(|shelf| shelf.search(words)) {
            Ok(series) => (series, None),
            Err(error) => {
                let copies = self.copies(id);
                let here = copies.map(|copies| copies.search(words));
                (here.unwrap_or_default(), Some(error))
            }
        }
    }

    /// What the names of the books of a catalogue start with: only this device
    /// knows them.
    pub fn catalogue(&self, id: ShelfId) -> Option<String> {
        let linked = self.linked();
        let server = linked.server(id)?;
        (!server.kind.is_told_places()).then(|| format!("{} ", server.owner))
    }

    /// Forgets a server, and removes what is kept of it.
    pub fn unlink(&self, id: ShelfId) -> io::Result<()> {
        let mut linked = self.linked();
        let place = linked.servers.iter().position(|it| it.id == id);
        let Some(place) = place else {
            return Ok(());
        };
        let server = linked.servers.remove(place);
        drop(linked);
        let owner = server.owner.clone();
        server.close();
        let removed = self.store.remove(&owner);
        let covers = self.covers.as_ref().map_or(Ok(()), |it| it.remove(&owner));
        removed.and(covers).and(self.places.forget(&owner))
    }

    /// Removes the copies of the readers who are not signed in any more: nobody
    /// could see them.
    pub fn forget_others(&self) -> io::Result<()> {
        let linked = self.linked();
        let owners: Vec<&str> = linked.servers.iter().map(|it| &*it.owner).collect();
        let removed = self.store.remove_others(&owners);
        let covers = self
            .covers
            .as_ref()
            .map_or(Ok(()), |it| it.remove_others(&owners));
        removed.and(covers)
    }

    /// The file of a cover. One of a server that was read before is there at once,
    /// and without its server.
    pub fn cover(&self, id: ShelfId, of: &Cover) -> Result<Vec<u8>> {
        let shelf = self.of(id)?;
        let kept = {
            let linked = self.linked();
            linked.server(id).and_then(|server| server.covers.clone())
        };
        let copied = self.copies(id).and_then(|copies| copies.cover(of));
        let (Some(kept), None) = (kept, &copied) else {
            return copied.map_or_else(|| shelf.cover(of), Ok);
        };
        let name = match of {
            Cover::Series(id) => format!("series {id}"),
            Cover::Book(id) => format!("book {id}"),
        };
        let of = of.clone();
        let fetch = move || match shelf.cover(&of) {
            Err(
                Error::Gone | Error::Server(server::Error::Failed(ureq::Error::StatusCode(404))),
            ) => Ok(None),
            cover => cover.map(Some),
        };
        let cover = kept.get(&name, fetch)?;
        cover.ok_or(Error::Gone)
    }

    /// The copies of the books of this server.
    pub fn copies(&self, id: ShelfId) -> Option<Arc<Copies>> {
        Some(self.copied(id)?.1)
    }

    /// A server to copy from, and the copies.
    pub fn copied(&self, id: ShelfId) -> Option<(Arc<dyn Shelf>, Arc<Copies>)> {
        let linked = self.linked();
        let kept = linked.server(id)?.copies.as_ref()?;
        Some((Arc::clone(&kept.from), Arc::clone(&kept.copies)))
    }

    pub fn of(&self, id: ShelfId) -> Result<Arc<dyn Shelf>> {
        if id == DRIVES {
            return Ok(Arc::clone(&self.drives) as Arc<dyn Shelf>);
        }
        let linked = self.linked();
        let server = linked.server(id).ok_or(Error::Gone)?;
        Ok(Arc::clone(&server.shelf))
    }

    /// What this is called from one run to the next, and whatever the servers
    /// were in between; `None` when its server is not linked any more.
    pub fn lasting_name(&self, key: &Key) -> Option<String> {
        if key.shelf == DRIVES {
            return Some(key.id.clone());
        }
        Some(format!("{} {}", self.owner(key.shelf)?, key.id))
    }

    /// The id of the book of a server which has this lasting name.
    pub fn book(&self, id: ShelfId, name: &str) -> Option<String> {
        let linked = self.linked();
        let book = name.strip_prefix(&linked.server(id)?.owner)?;
        Some(book.strip_prefix(' ')?.to_owned())
    }
}
