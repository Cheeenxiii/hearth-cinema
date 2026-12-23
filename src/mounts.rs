//! Follows the drives plugged into the console: tells what is on them each time
//! that one comes or goes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::thread;

use jiff::Timestamp;
use rustix::event::{PollFd, PollFlags, poll};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::drive::{self, Drive, Found, Written};
use crate::files;

/// What the kernel tells of the mounts of this process.
const MOUNTS: &str = "/proc/self/mountinfo";
/// Where udisks2 mounts the drives, on every distribution.
const UNDER: [&str; 2] = ["/run/media", "/media"];

/// What was read in a file, which is slow to read again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Known {
    size: u64,
    changed: Option<Timestamp>,
    written: Written,
}

/// By [`Found::id`].
type Book = HashMap<String, Known>;

/// Gives what is on the drives to `report`, until it returns false: at once by
/// the names of the files, and then with what is written in those never seen
/// before, which is remembered in `file`.
pub fn follow(file: PathBuf, report: impl Fn(Drive) -> bool + Send + 'static) -> io::Result<()> {
    let mounts = Mounts::open()?;
    thread::Builder::new()
        .name("drives".into())
        .spawn(move || {
            if let Err(error) = read_all(mounts, &file, report) {
                warn!(%error, "the drives are not followed any more");
            }
        })?;
    Ok(())
}

fn read_all(mut mounts: Mounts, file: &Path, report: impl Fn(Drive) -> bool) -> io::Result<()> {
    let mut book: Book = files::read(file)
        .unwrap_or_else(|error| {
            warn!(%error, "the files of the drives are read again");
            None
        })
        .unwrap_or_default();
    loop {
        let found = drive::find(&mounts.drives());
        let sorted = |book: &Book| {
            Drive::new(&found, |video| {
                let known = known(book, video);
                known.map(|it| it.written.clone()).unwrap_or_default()
            })
        };
        if !report(sorted(&book)) {
            return Ok(());
        }
        if read_new(&mounts, &found, &mut book)? {
            if !report(sorted(&book)) {
                return Ok(());
            }
            if let Err(error) = files::keep(file, &book) {
                warn!(%error, "what is on the drives is not kept");
            }
        }
        mounts.wait()?;
    }
}

/// Reads what is written in the files never seen before, until a drive comes or
/// goes. Tells whether there was anything.
fn read_new(mounts: &Mounts, found: &[Found], book: &mut Book) -> io::Result<bool> {
    let mut is_new = false;
    for video in found {
        if known(book, video).is_some() {
            continue;
        }
        if mounts.have_changed()? {
            break;
        }
        // Else the drive may be damaged, or going away: another time.
        if let Some(written) = drive::written_in(&video.path) {
            is_new = true;
            book.insert(
                video.id.clone(),
                Known {
                    size: video.size,
                    changed: video.changed,
                    written,
                },
            );
        }
    }
    Ok(is_new)
}

fn known<'a>(book: &'a Book, video: &Found) -> Option<&'a Known> {
    let known = book.get(&video.id)?;
    (known.size == video.size && known.changed == video.changed).then_some(known)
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
        .filter(|line| {
            mount_point(line).is_some_and(|at| UNDER.iter().any(|under| at.starts_with(under)))
        })
        .map(<[u8]>::to_vec)
        .collect()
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
            [PathBuf::from("/run/media/me/My films"), latin.into()]
        );
        Ok(())
    }
}
