//! Copies the songs on a thread of its own, one at a time.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use hearth_kit::copying::{self, Copying, Halt, Original, Part, Rests};
use hearth_kit::{files, http};
use tracing::warn;

use super::place::{ABOUT, PART, Place, SONG, WORDS, safe};
use super::{About, Chore, Download, Shared, Stage};
use crate::covers::WIDEST;
use crate::linking::Trouble;
use crate::server::{Error, Result, Server};

const TOLD_EVERY: Duration = Duration::from_secs(1);

pub(super) struct Copier {
    pub shared: Arc<Shared>,
    pub report: Box<dyn Fn() + Send>,
}

enum Job {
    Chore(Place, Chore),
    Copy(Place, Arc<dyn Server>, Box<About>),
}

impl Copier {
    /// Ends with the application.
    pub fn work(&self) {
        let mut rests = Rests::default();
        while let Some(job) = self.next() {
            match job {
                Job::Chore(place, chore) => self.do_chore(&place, chore),
                Job::Copy(place, server, about) => {
                    let halt = self.copy(&place, &*server, (*about).clone()).err();
                    self.settle(&about, halt, &mut rests);
                }
            }
            (self.report)();
        }
    }

    /// Waits for something to do. `None` once the application closes.
    fn next(&self) -> Option<Job> {
        let mut state = self.shared.state();
        loop {
            if let Some((place, chore)) = state.chores.pop_front() {
                return Some(Job::Chore(place, chore));
            }
            if state.is_closed {
                return None;
            }
            let now = Instant::now();
            let rest = state
                .rest_until
                .and_then(|it| it.checked_duration_since(now));
            let is_held = state.lacks_room || state.is_refused;
            let next = state.waiting.front().filter(|_| !is_held);
            let next = next.and_then(|song| state.downloads.get(song));
            if let (Some(download), Some(listener), None) = (next, &state.listener, rest) {
                let about = Box::new(download.about.clone());
                let job = Job::Copy(
                    listener.place.clone(),
                    Arc::clone(&listener.server),
                    about.clone(),
                );
                state.current = Some(about.song.id);
                return Some(job);
            }
            let changed = &self.shared.changed;
            state = match rest {
                Some(rest) => {
                    let waited = changed.wait_timeout(state, rest);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => changed.wait(state).unwrap_or_else(PoisonError::into_inner),
            };
        }
    }

    fn do_chore(&self, place: &Place, chore: Chore) {
        let done = match chore {
            Chore::Read => {
                self.read(place);
                self.tidy(place)
            }
            Chore::Note(songs) => change_asked(place, |asked| {
                let known: HashSet<_> = asked.iter().map(|it| it.song.id.clone()).collect();
                let is_new = |about: &About| !known.contains(&about.song.id);
                asked.extend(songs.into_iter().filter(is_new));
            }),
            Chore::Remove(songs) => self.remove(place, &songs),
            Chore::KeepPlaylists(playlists) => files::keep(&place.playlists(), &playlists),
        };
        if let Err(error) = done {
            warn!(%error, "what is downloaded is not kept as it is");
        }
    }

    /// Finds the downloads of a listener, as they were left.
    fn read(&self, place: &Place) {
        let mut kept = read(place);
        let mut state = self.shared.state();
        if !state.is_at(place) {
            return;
        }
        kept.retain(|it| !state.is_to_remove(place, &it.about.song.id));
        // Those that were asked for meanwhile come last.
        let mut waiting: Vec<_> = kept
            .iter()
            .filter(|it| it.stage == Stage::Pending)
            .map(|it| it.about.song.id.clone())
            .collect();
        let kept = kept.into_iter();
        let kept = kept.map(|it| (it.about.song.id.clone(), it));
        state.downloads.extend(kept);
        let asked = mem::take(&mut state.waiting).into_iter();
        let known: HashSet<_> = waiting.iter().cloned().collect();
        let is_new = |song: &String| {
            let stage = state.downloads.get(song).map(|it| it.stage);
            stage == Some(Stage::Pending) && !known.contains(song)
        };
        waiting.extend(asked.filter(is_new));
        state.waiting = waiting.into();
        state.edition += 1;
    }

    fn remove(&self, place: &Place, songs: &HashSet<String>) -> io::Result<()> {
        let forget = || {
            change_asked(place, |asked| {
                asked.retain(|about| !songs.contains(&about.song.id));
            })
        };
        let forgotten = noted_around(forget, || {
            for song in songs {
                remove(&place.song(song));
            }
        });
        // There may be enough now.
        self.shared.state().lacks_room = false;
        forgotten.and(self.tidy(place))
    }

    /// Removes the covers that no song has any more.
    fn tidy(&self, place: &Place) -> io::Result<()> {
        let covers: HashSet<_> = {
            let state = self.shared.state();
            if !state.is_at(place) {
                return Ok(());
            }
            let downloads = state.downloads.values();
            downloads.filter_map(|it| it.about.cover.clone()).collect()
        };
        for cover in entries(&place.covers())? {
            let name = cover.file_name().and_then(|name| name.to_str());
            if name.is_none_or(|name| !covers.contains(name)) {
                or_gone(fs::remove_file(cover))?;
            }
        }
        Ok(())
    }

    /// Follows the end of a copy, whole or not.
    fn settle(&self, about: &About, halt: Option<Halt>, rests: &mut Rests) {
        let mut state = self.shared.state();
        state.current = None;
        let Some(download) = state.same(about) else {
            return;
        };
        let has_progressed = mem::take(&mut download.has_progressed);
        match halt {
            None => download.stage = Stage::Done,
            Some(Halt::Gone) => download.stage = Stage::Gone,
            _ => {}
        }
        let is_over = download.stage != Stage::Pending;
        let song = &about.song.id;
        if is_over {
            state.waiting.retain(|it| it != song);
            state.edition += 1;
        }
        if has_progressed || is_over {
            *rests = Rests::default();
        } else if halt.as_ref().is_some_and(Halt::is_trouble) {
            state.rest_until = Some(Instant::now() + rests.take());
            // The trouble may be with this one alone.
            state.waiting.retain(|it| it != song);
            state.waiting.push_back(song.clone());
        }
        match halt {
            None | Some(Halt::Stopped) => {}
            Some(Halt::NoRoom) => state.lacks_room = true,
            Some(Halt::Gone) => warn!("a song that is to be copied is gone"),
            // To insist would look like an attack.
            Some(Halt::Server(error)) if Trouble::from(&error).is_of_account() => {
                state.is_refused = true;
                warn!(%error, "nothing more is downloaded with this account");
            }
            Some(error) => warn!(%error, "a download is to go on later"),
        }
    }

    fn copy(&self, place: &Place, server: &dyn Server, about: About) -> Result<(), Halt> {
        let directory = place.song(&about.song.id);
        fs::create_dir_all(&directory)?;
        let (part, song) = (directory.join(PART), directory.join(SONG));
        let mut copy = SongCopy {
            copier: self,
            place,
            server,
            directory,
            about,
            told: Instant::now(),
        };
        if !copy.about.is_ready {
            copy.gather()?;
        }
        copying::copy(&mut copy, &part, &song)
    }
}

/// A song that is being copied.
struct SongCopy<'a> {
    copier: &'a Copier,
    place: &'a Place,
    server: &'a dyn Server,
    directory: PathBuf,
    about: About,
    told: Instant,
}

impl SongCopy<'_> {
    /// Reads all that goes with the song. What the server cannot give is left out.
    fn gather(&mut self) -> Result<(), Halt> {
        if let Some(words) = given(self.server.lyrics(&self.about.song.id))? {
            files::keep(&self.directory.join(WORDS), &words)?;
        }
        self.about.cover = self.cover()?;
        self.about.is_ready = true;
        self.note()
    }

    /// Its cover, which other songs of its album may have already. A server can give
    /// each song a name of its own for the same one.
    fn cover(&self) -> Result<Option<String>, Halt> {
        let Some(name) = &self.about.song.cover else {
            return Ok(None);
        };
        let known = self.copier.shared.state().cover(name).map(str::to_owned);
        if known.is_some() {
            return Ok(known);
        }
        let Some(picture) = given(self.server.cover(name, WIDEST))? else {
            return Ok(None);
        };
        let file = safe(&picture);
        files::replace(&self.place.cover(&file), &picture)?;
        Ok(Some(file))
    }

    /// Changes what is told of it, unless the copy is to stop.
    fn change(&self, change: impl FnOnce(&mut Download)) -> Result<(), Halt> {
        let mut state = self.copier.shared.state();
        if state.is_closed || !state.chores.is_empty() {
            return Err(Halt::Stopped);
        }
        change(state.same(&self.about).ok_or(Halt::Stopped)?);
        Ok(())
    }
}

impl Copying for SongCopy<'_> {
    fn original(&mut self) -> &mut Original {
        &mut self.about.original
    }

    fn part(&self, start: u64, length: u64, version: Option<&str>) -> Result<Part, Halt> {
        let song = &self.about.song.id;
        Ok(self.server.part(song, start, length, version)?)
    }

    fn note(&mut self) -> Result<(), Halt> {
        self.change(|download| download.about.clone_from(&self.about))?;
        files::keep(&self.directory.join(ABOUT), &self.about)?;
        Ok(())
    }

    /// Unless the copy is to stop.
    fn tell(&mut self, received: u64, has_progressed: bool) -> Result<(), Halt> {
        self.change(|download| {
            download.has_progressed |= has_progressed;
            download.received = received;
        })?;
        if self.told.elapsed() >= TOLD_EVERY {
            self.told = Instant::now();
            (self.copier.report)();
        }
        Ok(())
    }
}

/// What goes with a song: `None` when it has none or when the server fails to give it,
/// but an error when it may give it later.
fn given<T>(read: Result<Option<T>>) -> Result<Option<T>, Halt> {
    match read {
        Err(
            error @ (Error::Failed { .. }
            | Error::Http(http::Error::Failed(_) | http::Error::Missing)),
        ) => {
            warn!(%error, "something that goes with a song is missing");
            Ok(None)
        }
        read => Ok(read?),
    }
}

/// The downloads of a listener, those that were asked for first at the start.
fn read(place: &Place) -> Vec<Download> {
    let mut downloads = Vec::new();
    let directories = entries(&place.songs()).unwrap_or_else(|error| {
        warn!(%error, "the downloads are not read");
        Vec::new()
    });
    for directory in directories {
        match read_one(&directory) {
            Ok(Some(download)) => downloads.push(download),
            // It was being removed.
            Ok(None) => remove(&directory),
            Err(error) => warn!(%error, "a download is not read"),
        }
    }
    let begun: HashSet<_> = downloads
        .iter()
        .map(|it| it.about.song.id.clone())
        .collect();
    let others = asked(place).into_iter();
    let others = others.filter(|about| !begun.contains(&about.song.id));
    downloads.extend(others.map(|about| Download::new(about, Stage::Pending)));
    downloads.sort_by_key(|it| (it.about.asked, it.about.rank));
    downloads
}

fn read_one(directory: &Path) -> io::Result<Option<Download>> {
    let Some(about) = files::read(&directory.join(ABOUT))? else {
        return Ok(None);
    };
    let is_done = directory.join(SONG).try_exists()?;
    let stage = if is_done { Stage::Done } else { Stage::Pending };
    Ok(Some(Download::new(about, stage)))
}

/// The songs that were asked for, and that are not whole.
fn asked(place: &Place) -> Vec<About> {
    let asked = files::read(&place.asked()).unwrap_or_else(|error| {
        warn!(%error, "some songs are not to be downloaded any more");
        None
    });
    let mut asked: Vec<About> = asked.unwrap_or_default();
    asked.retain(|about| !place.song(&about.song.id).join(SONG).exists());
    asked
}

fn change_asked(place: &Place, change: impl FnOnce(&mut Vec<About>)) -> io::Result<()> {
    let mut asked = asked(place);
    change(&mut asked);
    files::keep(&place.asked(), &asked)
}

/// Notes something before the disk changes, so that a cut does not undo it. A full disk
/// may only take the note after.
fn noted_around(note: impl Fn() -> io::Result<()>, change: impl FnOnce()) -> io::Result<()> {
    let noted = note();
    change();
    noted.or_else(|_| note())
}

fn entries(directory: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(directory) {
        Ok(entries) => Ok(entries.flatten().map(|entry| entry.path()).collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn remove(directory: &Path) {
    // What would be left without it is removed another time.
    let removed = or_gone(fs::remove_file(directory.join(ABOUT)));
    let removed = removed.and_then(|()| or_gone(fs::remove_dir_all(directory)));
    if let Err(error) = removed {
        warn!(%error, "a download is not removed");
    }
}

fn or_gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_full_disk_is_noted_on_once_there_is_room() {
        let (is_full, attempts) = (Cell::new(true), Cell::new(0));
        let note = || {
            attempts.set(attempts.get() + 1);
            if is_full.get() {
                Err(io::ErrorKind::StorageFull.into())
            } else {
                Ok(())
            }
        };
        assert!(noted_around(note, || {}).is_err());
        attempts.set(0);
        assert!(noted_around(note, || is_full.set(false)).is_ok());
        assert_eq!(attempts.get(), 2);
        attempts.set(0);
        assert!(noted_around(note, || {}).is_ok());
        assert_eq!(attempts.get(), 1);
    }
}
