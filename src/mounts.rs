//! Follows the drives plugged into the console: tells what is on them each time
//! that one comes or goes.

#[cfg_attr(windows, path = "mounts/windows.rs")]
#[cfg_attr(not(windows), path = "mounts/linux.rs")]
mod system;

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::{error, warn};

use crate::drive::{self, Contents, Drive, Files, Found};
use crate::files;

use system::Mounts;

/// While the files are read, what is known is told, and kept, this often.
const TOLD_EVERY: Duration = Duration::from_secs(10);

/// What was read in a file, which is slow to read again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Known {
    changed: Option<Timestamp>,
    contents: Contents,
}

/// By [`Found::id`].
type Book = HashMap<String, Known>;

/// Keeps the drives for the film that plays: what can wait does not read them
/// then.
#[derive(Debug, Default)]
pub struct Gate {
    is_closed: Mutex<bool>,
    opened: Condvar,
}

impl Gate {
    pub fn close(&self, is_closed: bool) {
        *self.is_closed() = is_closed;
        self.opened.notify_all();
    }

    /// Waits until it is open.
    pub fn pass(&self) {
        let is_closed = self
            .opened
            .wait_while(self.is_closed(), |is_closed| *is_closed);
        drop(is_closed);
    }

    fn is_closed(&self) -> MutexGuard<'_, bool> {
        self.is_closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Gives what is on the drives to `report`, until it returns false: at once by
/// the names of the files, and then with what is in those never seen before,
/// which is remembered in `file`. They are only read while `gate` is open.
pub fn follow(
    file: PathBuf,
    gate: Arc<Gate>,
    report: impl Fn(Drive) -> bool + Send + 'static,
) -> io::Result<()> {
    let mut follower = Follower {
        mounts: Mounts::open()?,
        book: files::read(&file)
            .unwrap_or_else(|error| {
                warn!(%error, "the files of the drives are read again");
                None
            })
            .unwrap_or_default(),
        file,
        gate,
        report,
    };
    thread::Builder::new()
        .name("drives".into())
        .spawn(move || {
            if let Err(error) = follower.follow() {
                error!(%error, "the drives are not followed any more");
            }
        })?;
    Ok(())
}

struct Follower<R> {
    mounts: Mounts,
    book: Book,
    file: PathBuf,
    gate: Arc<Gate>,
    report: R,
}

impl<R: Fn(Drive) -> bool> Follower<R> {
    fn follow(&mut self) -> io::Result<()> {
        loop {
            let files = drive::find(&self.mounts.drives());
            if !self.tell(&files) || !self.read_new(&files)? {
                return Ok(());
            }
            self.mounts.wait()?;
        }
    }

    /// False once nobody listens any more.
    fn tell(&self, files: &Files) -> bool {
        (self.report)(Drive::new(files, |video| known(&self.book, video)))
    }

    /// Reads the files never seen before, until a drive comes or goes. False
    /// once nobody listens any more.
    fn read_new(&mut self, files: &Files) -> io::Result<bool> {
        let mut told = Instant::now();
        let mut is_new = false;
        for video in &files.videos {
            if known(&self.book, video).is_some() {
                continue;
            }
            self.gate.pass();
            if self.mounts.have_changed()? {
                break;
            }
            match drive::read(&video.path) {
                Ok(contents) => {
                    let changed = video.changed;
                    let known = Known { changed, contents };
                    self.book.insert(video.id.clone(), known);
                    is_new = true;
                }
                // It may be going away: another time.
                Err(error) => warn!(%error, "a file of the drive is not read"),
            }
            if is_new && told.elapsed() >= TOLD_EVERY {
                self.keep();
                if !self.tell(files) {
                    return Ok(false);
                }
                (told, is_new) = (Instant::now(), false);
            }
        }
        if is_new {
            self.keep();
        }
        Ok(!is_new || self.tell(files))
    }

    fn keep(&self) {
        if let Err(error) = files::keep(&self.file, &self.book) {
            warn!(%error, "what is on the drives is not kept");
        }
    }
}

fn known<'a>(book: &'a Book, video: &Found) -> Option<&'a Contents> {
    let known = book.get(&video.id)?;
    (known.changed == video.changed).then_some(&known.contents)
}
