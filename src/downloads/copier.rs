//! Copies the videos on a thread of its own, one at a time.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use hearth_kit::files;
use hearth_kit::jellyfin::Account;
use tracing::warn;

use super::{ABOUT, About, Chore, Download, FILM, PART, Shared, Stage, directory_of, within};
use crate::jellyfin::{Error, Part, Server};
use crate::pictures::{Kind, Picture};
use crate::tracks::SubtitlesFile;

/// How much of a film is asked for at once, in bytes: little enough to arrive
/// within the time that a request is given, on a slow network too.
const STEP: u64 = 4 << 20;
const BUFFER: usize = 256 << 10;
/// What the console keeps free for all the rest, in bytes.
const RESERVE: u64 = 1 << 30;
const TOLD_EVERY: Duration = Duration::from_secs(1);
/// After a failure, twice as long each time.
const SHORTEST_REST: Duration = Duration::from_secs(5);
const LONGEST_REST: Duration = Duration::from_secs(5 * 60);

pub(super) struct Copier {
    pub directory: PathBuf,
    pub shared: Arc<Shared>,
}

enum Job {
    Chore(Chore),
    Copy(Account, Box<About>),
}

/// Why a video is not whole.
#[derive(Debug, thiserror::Error)]
enum Halt {
    /// The viewer wants it no more, or watches something.
    #[error("the copy is not to go on now")]
    Stopped,
    #[error("the console has not enough room")]
    NoRoom,
    #[error("the server has the video no more")]
    Gone,
    #[error(transparent)]
    Server(Error),
    #[error(transparent)]
    Disk(io::Error),
    /// The connection was lost.
    #[error("the video is cut short: {0}")]
    Short(io::Error),
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        match error {
            Error::Missing => Self::Gone,
            error => Self::Server(error),
        }
    }
}

impl From<io::Error> for Halt {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::NoRoom,
            _ => Self::Disk(error),
        }
    }
}

impl Copier {
    /// Ends with the application.
    pub fn work(&self) {
        let mut rest = SHORTEST_REST;
        while let Some(job) = self.next() {
            match job {
                Job::Chore(chore) => self.do_chore(chore),
                Job::Copy(account, about) => {
                    let halt = self.copy(&account, (*about).clone()).err();
                    self.settle(&about, halt, &mut rest);
                }
            }
            self.shared.report();
        }
    }

    /// Waits for something to do. `None` once the application closes.
    fn next(&self) -> Option<Job> {
        let mut state = self.shared.state();
        loop {
            if let Some(chore) = state.chores.pop_front() {
                return Some(Job::Chore(chore));
            }
            if state.is_closed {
                return None;
            }
            let now = Instant::now();
            let rest = state
                .rest_until
                .and_then(|it| it.checked_duration_since(now));
            let mut downloads = state.downloads.iter();
            let pending = downloads.find(|it| it.stage == Stage::Pending);
            let next = pending.zip(state.account.clone());
            if let (Some((download, account)), None, false) = (next, rest, state.is_stopped()) {
                let about = Box::new(download.about.clone());
                state.current = Some(about.video.clone());
                return Some(Job::Copy(account, about));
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

    fn do_chore(&self, chore: Chore) {
        match chore {
            Chore::Read(viewer) => {
                let Some(directory) = within(&self.directory, &viewer) else {
                    warn!("the viewer has no proper name");
                    return;
                };
                let mut kept = read(&directory);
                let mut state = self.shared.state();
                if !state.is_of(&viewer) {
                    return;
                }
                kept.retain(|it| !state.is_to_remove(&viewer, &it.about.video));
                state.is_reading = false;
                if mem::take(&mut state.is_cancelled) {
                    let given_up = kept.extract_if(.., |it| it.stage == Stage::Pending);
                    let chores = given_up.map(|it| Chore::Remove(viewer.clone(), it.about.video));
                    state.chores.extend(chores);
                }
                let asked_meanwhile = mem::replace(&mut state.downloads, kept);
                for download in asked_meanwhile {
                    if state.find(&download.about.video).is_none() {
                        state.downloads.push(download);
                    }
                }
            }
            Chore::Note(viewer, about) => {
                let Some(directory) = directory_of(&self.directory, &viewer, &about.video) else {
                    warn!("a video has no proper name");
                    return;
                };
                let file = directory.join(ABOUT);
                // It may have been here before the viewer's list was read.
                if let Ok(false) = file.try_exists()
                    && let Err(error) = files::keep(&file, &about)
                {
                    warn!(%error, "a download will be forgotten");
                }
            }
            Chore::Remove(viewer, video) => {
                if let Some(directory) = directory_of(&self.directory, &viewer, &video) {
                    remove(&directory);
                }
                // There may be enough now.
                for download in &mut self.shared.state().downloads {
                    if download.stage == Stage::NoRoom {
                        download.stage = Stage::Pending;
                    }
                }
            }
        }
    }

    /// Follows the end of a copy, whole or not.
    fn settle(&self, about: &About, halt: Option<Halt>, rest: &mut Duration) {
        let mut state = self.shared.state();
        state.current = None;
        let Some(download) = state.same(about) else {
            return;
        };
        if mem::take(&mut download.has_progressed) {
            *rest = SHORTEST_REST;
        } else if matches!(halt, Some(Halt::Server(_) | Halt::Disk(_) | Halt::Short(_))) {
            state.rest_until = Some(Instant::now() + *rest);
            *rest = LONGEST_REST.min(*rest * 2);
            // The trouble may be with this one alone.
            state.put_last(&about.video);
        }
        let Some(download) = state.same(about) else {
            return;
        };
        match halt {
            None => download.stage = Stage::Done,
            Some(Halt::NoRoom) => download.stage = Stage::NoRoom,
            Some(Halt::Gone) => download.stage = Stage::Gone,
            Some(Halt::Stopped) => {}
            Some(error) => warn!(%error, "a download is to go on later"),
        }
    }

    fn copy(&self, account: &Account, about: About) -> Result<(), Halt> {
        let viewer = &account.session.viewer;
        let directory = directory_of(&self.directory, viewer, &about.video).ok_or(Halt::Gone)?;
        let mut copy = Copy {
            shared: &self.shared,
            server: Server::of(account),
            account,
            directory,
            about,
            had: 0,
            told: Instant::now(),
        };
        fs::create_dir_all(&copy.directory)?;
        if !copy.about.is_ready {
            copy.gather()?;
        }
        copy.film()
    }
}

/// A video that is being copied.
struct Copy<'a> {
    shared: &'a Shared,
    server: Server,
    account: &'a Account,
    directory: PathBuf,
    about: About,
    /// How much was here before.
    had: u64,
    told: Instant,
}

impl Copy<'_> {
    /// Reads all that goes with the film. What the server cannot give is left
    /// out.
    fn gather(&mut self) -> Result<(), Halt> {
        let (server, session) = (&self.server, &self.account.session);
        let about = &mut self.about;
        about.subtitles.clear();
        let mut pictures = Vec::new();
        let subtitles = given(server.subtitles(session, &about.video))?;
        for (place, file) in subtitles.into_iter().flatten().enumerate() {
            go_on(self.shared, about)?;
            let extension = file.location.rsplit('.').next().unwrap_or_default();
            let name = format!("subtitles-{place}.{extension}");
            if let Some(content) = given(server.subtitles_file(&file.location))? {
                files::replace(&self.directory.join(&name), &content)?;
                about.subtitles.push(SubtitlesFile {
                    location: name,
                    ..file
                });
            }
        }
        go_on(self.shared, about)?;
        if let Some(course) = given(server.course(session, &about.video))? {
            (about.intro, about.credits) = (course.intro, course.credits);
        }
        for (kind, of, version, file) in about.pictures() {
            go_on(self.shared, about)?;
            let picture = Picture {
                kind,
                of: of.to_owned(),
                version: version.to_owned(),
                width: width(kind),
            };
            if let Some(content) = given(server.picture(&picture))? {
                files::replace(&self.directory.join(file), &content)?;
                pictures.push(file.to_owned());
            }
        }
        about.pictures = pictures;
        about.is_ready = true;
        self.note()
    }

    /// Copies what is missing of the film.
    fn film(&mut self) -> Result<(), Halt> {
        let path = self.directory.join(PART);
        let mut file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)?;
        // What is here is of no use without the size and the version.
        let mut received = match self.about.size {
            Some(_) => file.metadata()?.len(),
            None => 0,
        };
        self.had = received;
        while self.about.size != Some(received) {
            let version = self.about.version.as_deref();
            let part = match self.server.part(&self.about.video, received, STEP, version) {
                // The file has shrunk.
                Err(Error::Failed(ureq::Error::StatusCode(416))) if received > 0 => {
                    (self.about.size, self.about.version) = (None, None);
                    received = 0;
                    continue;
                }
                part => part?,
            };
            if part.start > received {
                return Err(Halt::Gone);
            }
            let is_same = self.about.size == Some(part.size) && self.about.version == part.version;
            if !is_same && part.start > 0 {
                (self.about.size, self.about.version) = (None, None);
                received = 0;
                continue;
            }
            file.set_len(part.start)?;
            file.seek(SeekFrom::Start(part.start))?;
            if !is_same {
                // What was here must never pass for a part of this version.
                file.sync_all()?;
                self.about.size = Some(part.size);
                self.about.version.clone_from(&part.version);
                self.note()?;
            }
            if fs4::available_space(&self.directory)?
                < part.size.saturating_sub(part.start) + RESERVE
            {
                return Err(Halt::NoRoom);
            }
            received = self.write(&mut file, part)?;
        }
        file.sync_all()?;
        fs::rename(&path, self.directory.join(FILM))?;
        Ok(())
    }

    /// Gives how much of the film is here then.
    fn write(&mut self, file: &mut File, part: Part) -> Result<u64, Halt> {
        let Part {
            start,
            size,
            mut content,
            ..
        } = part;
        let mut received = start;
        let mut buffer = vec![0; BUFFER];
        self.tell(received)?;
        while received < size {
            let read = content.read(&mut buffer).map_err(Halt::Short)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            received += read as u64;
            self.tell(received)?;
        }
        if received == start {
            return Err(Halt::Short(io::ErrorKind::UnexpectedEof.into()));
        }
        Ok(received)
    }

    /// Tells how much is here, unless the copy is to stop.
    fn tell(&mut self, received: u64) -> Result<(), Halt> {
        self.change(|download| {
            download.has_progressed |= received > self.had;
            download.received = received;
        })?;
        if self.told.elapsed() >= TOLD_EVERY {
            self.told = Instant::now();
            self.shared.report();
        }
        Ok(())
    }

    /// Remembers what is known of it.
    fn note(&self) -> Result<(), Halt> {
        self.change(|download| download.about.clone_from(&self.about))?;
        files::keep(&self.directory.join(ABOUT), &self.about)?;
        Ok(())
    }

    /// Changes what is told of it, unless the copy is to stop.
    fn change(&self, change: impl FnOnce(&mut Download)) -> Result<(), Halt> {
        let mut state = self.shared.state();
        if state.is_closed || state.is_stopped() || !state.chores.is_empty() {
            return Err(Halt::Stopped);
        }
        change(state.same(&self.about).ok_or(Halt::Stopped)?);
        Ok(())
    }
}

/// Fails once the server is to be left alone, before it is asked for more.
fn go_on(shared: &Shared, about: &About) -> Result<(), Halt> {
    let mut state = shared.state();
    let is_wanted = !state.is_closed && !state.is_stopped() && state.same(about).is_some();
    is_wanted.then_some(()).ok_or(Halt::Stopped)
}

/// What goes with a film: `None` when the server fails to give it, but an error
/// when it may give it later.
fn given<T>(read: Result<T, Error>) -> Result<Option<T>, Halt> {
    match read {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.is_absence() || matches!(error, Error::Refused) => Err(error.into()),
        Err(error) => {
            warn!(%error, "something that goes with the film is missing");
            Ok(None)
        }
    }
}

/// In pixels, as wide as a television shows it.
fn width(kind: Kind) -> u32 {
    match kind {
        Kind::Backdrop => 1920,
        Kind::Still => 1000,
        _ => 800,
    }
}

/// The downloads of a viewer, as they were left, the first asked for first.
fn read(directory: &Path) -> Vec<Download> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                warn!(%error, "the downloads are not read");
            }
            return Vec::new();
        }
    };
    let mut downloads = Vec::new();
    for directory in entries.flatten().map(|entry| entry.path()) {
        match read_one(&directory) {
            Ok(Some(download)) => downloads.push(download),
            // It was being removed.
            Ok(None) => remove(&directory),
            Err(error) => warn!(%error, "a download is not read"),
        }
    }
    downloads.sort_by_key(|it| it.about.asked);
    downloads
}

fn read_one(directory: &Path) -> io::Result<Option<Download>> {
    let Some(about) = files::read::<About>(&directory.join(ABOUT))? else {
        return Ok(None);
    };
    let is_done = directory.join(FILM).try_exists()?;
    let received = match fs::metadata(directory.join(PART)) {
        Ok(part) => part.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error),
    };
    Ok(Some(Download {
        about,
        stage: if is_done { Stage::Done } else { Stage::Pending },
        received,
        has_progressed: false,
    }))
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
