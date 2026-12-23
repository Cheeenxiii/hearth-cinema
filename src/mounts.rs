//! Follows the drives plugged into the console: tells what is on them each time
//! that one comes or goes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rustix::event::{PollFd, PollFlags, poll};
use serde::{Deserialize, Serialize};
use tracing::{error, warn};

use crate::drive::{self, Contents, Drive, Files, Found};
use crate::files;
use crate::hearth;

/// What the kernel tells of the mounts of this process.
const MOUNTS: &str = "/proc/self/mountinfo";
/// Where the drives are: in Hearth, or where udisks2 mounts them on the other
/// systems.
const UNDER: [&str; 3] = [hearth::DRIVES, "/run/media", "/media"];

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

/// The mounts of the drives, as they were last read.
struct Mounts {
    /// Tells when any mount changes.
    watched: File,
    /// A line of [`MOUNTS`] for each, in the encoding of its label.
    drives: Vec<Vec<u8>>,
}

impl Mounts {
    fn open() -> io::Result<Self> {
        Ok(Self {
            watched: File::open(MOUNTS)?,
            drives: of_drives(&fs::read(MOUNTS)?),
        })
    }

    /// Where they are.
    fn drives(&self) -> Vec<PathBuf> {
        let drives = self.drives.iter();
        drives.filter_map(|line| mount_point(line)).collect()
    }

    fn have_changed(&self) -> io::Result<bool> {
        Ok(of_drives(&fs::read(MOUNTS)?) != self.drives)
    }

    /// Waits until a drive comes or goes.
    fn wait(&mut self) -> io::Result<()> {
        while !self.have_changed()? {
            let mut watched = [PollFd::new(&self.watched, PollFlags::PRI)];
            poll(&mut watched, None)?;
        }
        self.drives = of_drives(&fs::read(MOUNTS)?);
        Ok(())
    }
}

fn of_drives(mounts: &[u8]) -> Vec<Vec<u8>> {
    let lines = mounts.split(|byte| *byte == b'\n');
    lines
        .filter(|line| mount_point(line).is_some_and(|at| is_drive(&at)))
        .map(<[u8]>::to_vec)
        .collect()
}

fn is_drive(at: &Path) -> bool {
    UNDER
        .iter()
        // The directory of the drives can be a mount too.
        .any(|under| at.starts_with(under) && at != Path::new(under))
}

/// Where the mount of a line is: its fifth field, where the spaces and a few
/// others are written as their number in base eight.
fn mount_point(line: &[u8]) -> Option<PathBuf> {
    let field = line.split(|byte| *byte == b' ').nth(4)?;
    let mut path = Vec::with_capacity(field.len());
    let mut rest = field;
    while let Some((&byte, after)) = rest.split_first() {
        let number = after.get(..3).filter(|_| byte == b'\\');
        let number = number.and_then(|it| u8::from_str_radix(str::from_utf8(it).ok()?, 8).ok());
        path.push(number.unwrap_or(byte));
        rest = if number.is_some() { &after[3..] } else { after };
    }
    Some(OsString::from_vec(path).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_drives_are_followed() -> io::Result<()> {
        let mounts = b"22 29 0:21 / /proc rw,relatime - proc proc rw\n\
            90 29 8:17 / /run/media/me/My\\040films ro,nosuid - exfat /dev/sdb1 ro\n\
            93 29 0:27 /media /run/hearth/drives ro - tmpfs tmpfs rw\n\
            94 93 8:65 / /run/hearth/drives/me/TV ro - exfat /dev/sde1 ro\n\
            91 29 8:33 / /media/me/CAF\xc9 ro - vfat /dev/sdc1 ro\n\
            92 29 8:49 / /mediatheque rw - ext4 /dev/sdd1 rw\n";
        let drives = Mounts {
            watched: File::open("/dev/null")?,
            drives: of_drives(mounts),
        }
        .drives();
        let latin = OsString::from_vec(b"/media/me/CAF\xc9".to_vec());
        assert_eq!(
            drives,
            [
                PathBuf::from("/run/media/me/My films"),
                PathBuf::from("/run/hearth/drives/me/TV"),
                latin.into()
            ]
        );
        Ok(())
    }
}
