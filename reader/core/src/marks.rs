//! Where the reader is in the books of a server, until the server knows it: it
//! may be off, or refuse the reader until they sign in again.

use std::io;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use hearth_kit::notes::Notes;
use tracing::warn;

use crate::retry;
use crate::server;
use crate::shelf::{self, Progress};
use crate::shelves::Shelves;

/// Told that the server heard something, on the thread that tells it.
type Heard = Box<dyn Fn() + Send>;

/// The thread that tells the server ends with it, once it has told the last.
pub struct Marks {
    owed: Arc<Owed>,
    more: Sender<()>,
}

struct Teller {
    shelves: Arc<Shelves>,
    owed: Arc<Owed>,
    heard: Heard,
    /// Dropped last.
    _done: Sender<()>,
}

/// By the lasting names of the books.
pub struct Owed {
    marks: Mutex<Notes<Progress>>,
    /// The last places in the novels, which most servers do not keep as exactly.
    novels: Mutex<Notes<Progress>>,
}

fn lock(notes: &Mutex<Notes<Progress>>) -> MutexGuard<'_, Notes<Progress>> {
    notes.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Owed {
    pub fn new(marks: Notes<Progress>, novels: Notes<Progress>) -> Self {
        Self {
            marks: Mutex::new(marks),
            novels: Mutex::new(novels),
        }
    }

    fn keep(&self, book: &str, progress: Progress) -> io::Result<()> {
        let kept = lock(&self.marks).keep(book, progress);
        let mut novels = lock(&self.novels);
        kept.and(if progress.spot.is_some() {
            novels.keep(book, progress)
        } else if novels.of(book).is_some() {
            novels.forget(book)
        } else {
            Ok(())
        })
    }

    /// Forgets the marks of the books whose names start like this.
    pub fn forget_all(&self, start: &str) -> io::Result<()> {
        let forgotten = lock(&self.marks).forget_all(start);
        forgotten.and(lock(&self.novels).forget_all(start))
    }

    /// The last place that was kept here in a novel.
    pub fn last(&self, novel: &str) -> Option<Progress> {
        lock(&self.novels).of(novel)
    }

    /// Where the reader is in a book, if they read it since the server told.
    pub fn newer(&self, book: &str, told: Progress) -> Option<Progress> {
        // A mark that was taken off has no time, and is the last thing done.
        let is_newer = |owed: &Progress| owed.at.is_none() || owed.at > told.at;
        lock(&self.marks).of(book).filter(is_newer)
    }
}

impl Marks {
    /// `done` is closed once the thread has ended.
    pub fn open(
        owed: Arc<Owed>,
        shelves: Arc<Shelves>,
        heard: Heard,
        done: Sender<()>,
    ) -> io::Result<Self> {
        let teller = Teller {
            shelves,
            owed: Arc::clone(&owed),
            heard,
            _done: done,
        };
        let (more, asked) = mpsc::channel();
        thread::Builder::new()
            .name("marks".to_owned())
            .spawn(move || retry::until_done(&asked, || teller.tell()))?;
        Ok(Self { owed, more })
    }

    /// Keeps the mark of a book, and has the server told. Pages are turned
    /// faster than a server answers: only the last mark of a book counts.
    pub fn keep(&self, book: &str, progress: Progress) -> io::Result<()> {
        let kept = self.owed.keep(book, progress);
        // The thread lasts as long as this.
        let _ = self.more.send(());
        kept
    }
}

impl Teller {
    /// Tells the server that is linked all that it has not heard; false when
    /// something is left for later.
    fn tell(&self) -> bool {
        let owed = lock(&self.owed.marks).all();
        let mut is_all_told = true;
        let mut has_heard = false;
        for (name, progress) in owed {
            // It is for another server.
            let Some(book) = self.shelves.book(&name) else {
                is_all_told = false;
                continue;
            };
            // The reader may have signed out in the meantime.
            let Ok(shelf) = self.shelves.of(book.shelf) else {
                is_all_told = false;
                continue;
            };
            if let Err(error) = &shelf.mark(&book.id, progress) {
                warn!(%error, "the server does not know where the reader is");
                if shelf.libraries().is_err() {
                    return self.end(has_heard, false);
                }
                if !is_final(error) {
                    is_all_told = false;
                    continue;
                }
            }
            has_heard = true;
            let mut owed = lock(&self.owed.marks);
            // The reader may have turned a page in the meantime.
            if owed.of(&name) == Some(progress)
                && let Err(error) = owed.forget(&name)
            {
                warn!(%error, "the server will be told again where the reader is");
            }
        }
        self.end(has_heard, is_all_told)
    }

    fn end(&self, has_heard: bool, is_all_told: bool) -> bool {
        if has_heard {
            (self.heard)();
        }
        is_all_told
    }
}

/// Whether the server would never answer otherwise: it does not have the book
/// any more.
fn is_final(error: &shelf::Error) -> bool {
    matches!(
        error,
        shelf::Error::Gone
            | shelf::Error::Server(server::Error::Failed(ureq::Error::StatusCode(
                400 | 404 | 410
            )))
    )
}
