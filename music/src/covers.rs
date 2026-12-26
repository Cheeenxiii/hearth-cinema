//! The covers that the view shows, read on threads of their own.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hearth_kit::memo::Memo;
use hearth_kit::readers::{Count, Read, Readers};
use tracing::warn;

use crate::track::{self, Track};

/// None goes before the others. Few, as each holds a whole picture for a moment.
const READERS: Count = Count {
    threads: 2,
    others: 2,
};
/// As wide as a cover is ever shown. A server gives none wider.
pub const WIDEST: u32 = 1440;
/// In bytes: the last covers, as their files hold them, which are shown at
/// several sizes.
const MOST: usize = 32 << 20;

/// A view that waits for a cover. Dropped, it shows none.
pub trait Reply: Send {
    fn is_wanted(&self) -> bool;

    /// Gives the file of a picture, to show at most `width` wide.
    fn finish(self: Box<Self>, file: &[u8], width: u32);
}

pub struct Covers(Readers<Files>);

struct Files {
    /// The songs whose covers may be asked for, by their numbers.
    known: Mutex<HashMap<u64, Track>>,
    /// `None` for those that are missing.
    files: Memo<String, Option<Vec<u8>>>,
}

impl Covers {
    pub fn open() -> io::Result<Self> {
        let files = Files {
            known: Mutex::default(),
            files: Memo::new(MOST, |file| file.as_ref().map_or(0, Vec::len)),
        };
        Ok(Self(Readers::open(files, READERS)?))
    }

    /// Shows the covers of these songs, in place of the others.
    pub fn know<'a>(&self, tracks: impl IntoIterator<Item = &'a Track>) {
        let tracks = tracks.into_iter();
        let tracks = tracks.map(|track| (track.number(), track.clone()));
        *self.0.read().known() = tracks.collect();
    }

    /// Answers a view that asks for `<number of the song>/<width>`.
    pub fn show(&self, address: &str, reply: Box<dyn Reply>) {
        let asked = address
            .split_once('/')
            .and_then(|(number, width)| Some((number.parse().ok()?, width.parse().ok()?)));
        if let Some((number, width)) = asked
            && let Some(track) = self.0.read().known().get(&number).cloned()
        {
            self.0.ask((track, width, reply));
        }
    }

    /// Gives the cover of a song as its file holds it, or as its server gives it.
    pub fn give(&self, track: &Track, reply: Box<dyn Reply>) {
        self.0.ask((track.clone(), WIDEST, reply));
    }

    /// Forgets those that were read.
    pub fn forget(&self) {
        self.0.read().files.forget(|_| true);
    }

    /// Reads the cover of the song that comes next, before it is asked for.
    pub fn prepare(&self, next: Option<Track>) {
        self.0.prepare(next);
    }
}

impl Files {
    fn known(&self) -> MutexGuard<'_, HashMap<u64, Track>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The cover of a song, read only if it is still wanted by then: another
    /// thread may have tried to read it for a long time.
    fn file(&self, track: &Track, is_wanted: impl Fn() -> bool) -> Arc<Option<Vec<u8>>> {
        let read = || match is_wanted() {
            true => track.cover(WIDEST).map_err(Some),
            false => Err(None),
        };
        let file = self.files.get(&track.cover_name(), read);
        file.unwrap_or_else(|error: Option<track::Error>| {
            if let Some(error) = error {
                warn!(%error, "a cover is not read");
            }
            Arc::default()
        })
    }
}

impl Read for Files {
    /// A song, and the width of its cover.
    type Asked = (Track, u32, Box<dyn Reply>);
    type Ahead = Track;

    fn is_first(_: &Self::Asked) -> bool {
        false
    }

    fn is_wanted((_, _, reply): &Self::Asked) -> bool {
        reply.is_wanted()
    }

    fn answer(&self, (track, width, reply): Self::Asked) {
        if let Some(file) = &*self.file(&track, || reply.is_wanted()) {
            reply.finish(file, width);
        }
    }

    fn prepare(&self, track: Track) {
        self.file(&track, || true);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::mpsc::{self, RecvError, Sender};
    use std::thread;

    use super::*;
    use crate::drive::Found;
    use crate::library::Song;
    use crate::track::Source;

    struct Asked(Sender<Option<(Vec<u8>, u32)>>);

    impl Reply for Asked {
        fn is_wanted(&self) -> bool {
            true
        }

        fn finish(self: Box<Self>, file: &[u8], width: u32) {
            let _ = self.0.send(Some((file.to_vec(), width)));
        }
    }

    impl Drop for Asked {
        fn drop(&mut self) {
            let _ = self.0.send(None);
        }
    }

    /// A song beside a cover, which is the file `cover.jpg` of the directory.
    fn song(directory: &Path) -> io::Result<Track> {
        fs::write(directory.join("cover.jpg"), "red")?;
        let path = directory.join("song.mp3");
        fs::write(&path, "")?;
        let found = Found {
            path,
            place: "song.mp3".into(),
            id: "song".to_owned(),
            written: None,
        };
        Ok(Track::new(Song::default(), Source::Drive(found)))
    }

    fn ask(
        covers: &Covers,
        track: &Track,
        width: u32,
    ) -> Result<Option<(Vec<u8>, u32)>, RecvError> {
        let (tells, told) = mpsc::channel();
        let address = format!("{}/{width}", track.number());
        covers.show(&address, Box::new(Asked(tells)));
        told.recv()
    }

    #[test]
    fn a_cover_is_read_once_whatever_its_sizes() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let track = song(directory.path())?;
        let covers = Covers::open()?;
        assert_eq!(ask(&covers, &track, 300)?, None);
        covers.know([&track]);
        assert_eq!(ask(&covers, &track, 300)?, Some((b"red".to_vec(), 300)));
        fs::write(directory.path().join("cover.jpg"), "blue")?;
        assert_eq!(ask(&covers, &track, 16)?, Some((b"red".to_vec(), 16)));
        covers.know([]);
        assert_eq!(ask(&covers, &track, 16)?, None);
        Ok(())
    }

    #[test]
    fn the_next_cover_is_read_before_it_is_asked_for() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let track = song(directory.path())?;
        let covers = Covers::open()?;
        covers.know([&track]);
        covers.prepare(Some(track.clone()));
        let files = &covers.0.read().files;
        while files.get(&track.cover_name(), || Err(())).is_err() {
            thread::yield_now();
        }
        fs::write(directory.path().join("cover.jpg"), "blue")?;
        assert_eq!(ask(&covers, &track, 300)?, Some((b"red".to_vec(), 300)));
        Ok(())
    }

    #[test]
    fn a_cover_that_nobody_wants_any_more_is_not_read() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let track = song(directory.path())?;
        let covers = Covers::open()?;
        let files = covers.0.read();
        assert_eq!(*files.file(&track, || false), None);
        assert_eq!(*files.file(&track, || true), Some(b"red".to_vec()));
        Ok(())
    }
}
