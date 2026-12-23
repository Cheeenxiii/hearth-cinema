//! Copies the videos on a thread of its own, one at a time.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use rustix::fs::statvfs;
use tracing::warn;

use super::{ABOUT, About, FILM, PART, Shared, Stage, directory_of, remove};
use crate::account::Account;
use crate::files;
use crate::jellyfin::{Error, Part, Server};
use crate::pictures::{Kind, Picture};
use crate::tracks::SubtitlesFile;
use crate::worker::Worker;

/// How much of a film is asked for at once, in bytes.
const STEP: u64 = 64 << 20;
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
    pub keeper: Arc<Worker>,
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
            Error::Unplayable | Error::Failed(ureq::Error::StatusCode(404)) => Self::Gone,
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
    pub fn work(&self) {
        let mut rest = SHORTEST_REST;
        while let Some((account, about, received)) = self.next() {
            let video = about.video.clone();
            let halt = self.copy(&account, about).err();
            let mut state = self.shared.state();
            state.current = None;
            let viewer = &account.session.viewer;
            if !state.is_of(viewer) {
                continue;
            }
            let Some(download) = state.find_mut(&video) else {
                if let Some(directory) = directory_of(&self.directory, viewer, &video) {
                    self.keeper.run(move || remove(&directory));
                }
                continue;
            };
            match halt {
                None => download.stage = Stage::Done,
                Some(Halt::Stopped) => {}
                Some(Halt::NoRoom) => download.stage = Stage::NoRoom,
                Some(Halt::Gone) => download.stage = Stage::Gone,
                Some(error) => {
                    warn!(%error, "a download is to go on later");
                    if download.received == received {
                        state.rest_until = Some(Instant::now() + rest);
                        rest = LONGEST_REST.min(rest * 2);
                        // The trouble may be with this one alone.
                        state.put_last(&video);
                    } else {
                        rest = SHORTEST_REST;
                    }
                }
            }
            drop(state);
            (self.shared.report)();
        }
    }

    /// Waits for something to copy: gives how much of it is here too. `None`
    /// once the application closes.
    fn next(&self) -> Option<(Account, About, u64)> {
        let mut state = self.shared.state();
        loop {
            if state.is_closed {
                return None;
            }
            let now = Instant::now();
            let rest = state
                .rest_until
                .and_then(|it| it.checked_duration_since(now));
            let pending = state.downloads.iter().find(|it| it.stage == Stage::Pending);
            let next = pending.zip(state.account.clone());
            if let (Some((download, account)), None, false) = (next, rest, state.is_held) {
                let (about, received) = (download.about.clone(), download.received);
                state.current = Some(about.video.clone());
                return Some((account, about, received));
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

    fn copy(&self, account: &Account, about: About) -> Result<(), Halt> {
        let viewer = &account.session.viewer;
        let directory = directory_of(&self.directory, viewer, &about.video).ok_or(Halt::Gone)?;
        let mut copy = Copy {
            shared: &self.shared,
            server: account.server(),
            account,
            directory,
            about,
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
    told: Instant,
}

impl Copy<'_> {
    /// Reads all that goes with the film. What the server cannot give is left
    /// out.
    fn gather(&mut self) -> Result<(), Halt> {
        let (server, session) = (&self.server, &self.account.session);
        let about = &mut self.about;
        about.subtitles.clear();
        let subtitles = given(server.subtitles(session, &about.video))?;
        for (place, file) in subtitles.into_iter().flatten().enumerate() {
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
        if let Some(course) = given(server.course(session, &about.video))? {
            (about.intro, about.credits) = (course.intro, course.credits);
        }
        for (kind, of, version, file) in about.pictures() {
            let picture = Picture {
                kind,
                of: of.to_owned(),
                version: version.to_owned(),
                width: width(kind),
            };
            if let Some(content) = given(server.picture(&picture))? {
                files::replace(&self.directory.join(file), &content)?;
            }
        }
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
        while self.about.size != Some(received) {
            let version = self.about.version.as_deref();
            let part = match self.server.part(&self.about.video, received, STEP, version) {
                // The file has shrunk.
                Err(Error::Failed(ureq::Error::StatusCode(416))) if received > 0 => {
                    (self.about.size, received) = (None, 0);
                    continue;
                }
                part => part?,
            };
            if part.start > received {
                return Err(Halt::Gone);
            }
            if self.about.size != Some(part.size) || self.about.version != part.version {
                self.about.size = Some(part.size);
                self.about.version.clone_from(&part.version);
                self.note()?;
            }
            file.set_len(part.start)?;
            file.seek(SeekFrom::Start(part.start))?;
            if free(&self.directory)? < part.size.saturating_sub(part.start) + RESERVE {
                return Err(Halt::NoRoom);
            }
            received = self.write(&mut file, part)?;
        }
        file.sync_all()?;
        // It may have been asked for again meanwhile.
        self.note()?;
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
        let mut state = self.shared.state();
        if state.is_closed || state.is_held || !state.is_of(&self.account.session.viewer) {
            return Err(Halt::Stopped);
        }
        let download = state.find_mut(&self.about.video).ok_or(Halt::Stopped)?;
        download.received = received;
        drop(state);
        if self.told.elapsed() >= TOLD_EVERY {
            self.told = Instant::now();
            (self.shared.report)();
        }
        Ok(())
    }

    /// Remembers what is known of it.
    fn note(&self) -> Result<(), Halt> {
        files::keep(&self.directory.join(ABOUT), &self.about)?;
        if let Some(download) = self.shared.state().find_mut(&self.about.video) {
            download.about.clone_from(&self.about);
        }
        Ok(())
    }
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

/// What the disk has left, in bytes.
fn free(directory: &Path) -> io::Result<u64> {
    let disk = statvfs(directory)?;
    Ok(disk.f_bavail.saturating_mul(disk.f_frsize))
}
