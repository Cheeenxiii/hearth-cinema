//! The films and the episodes copied from the server to the console, to watch
//! them without it.
//!
//! Each has a directory of its own, with all that it needs. It is copied a part
//! at a time, so that a copy goes on where it was after the server, the network
//! or the application has gone away.

mod copier;

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use std::{fs, io, thread};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::account::Account;
use crate::artwork::{Art, Gallery};
use crate::files;
use crate::library::{self, EpisodeVideo, Library, Title, sort_key};
use crate::pictures;
use crate::playback::Course;
use crate::tracks::SubtitlesFile;
use crate::worker::Worker;
use copier::Copier;

const ABOUT: &str = "about.json";
const FILM: &str = "film";
/// The film, until it is whole.
const PART: &str = "film.part";

/// What is known of a video that is copied, kept beside its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct About {
    video: String,
    title: Title,
    /// `None` for a film.
    episode: Option<EpisodeVideo>,
    asked: Timestamp,
    /// Of its file on the server, once it is known, with its version.
    size: Option<u64>,
    version: Option<String>,
    /// All but the film is here: the fields below are known.
    is_ready: bool,
    /// In the same directory.
    subtitles: Vec<SubtitlesFile>,
    intro: Option<Range<f64>>,
    credits: Option<f64>,
}

impl About {
    /// The pictures that go with it: of what they are, their version, and the
    /// name of their file.
    fn pictures(&self) -> impl Iterator<Item = (pictures::Kind, &str, &str, &'static str)> {
        let (title, art) = (self.title.id.as_str(), &self.title.pictures);
        let still = self
            .episode
            .as_ref()
            .and_then(|it| it.episode.still.as_ref());
        [
            (pictures::Kind::Poster, title, &art.poster, "poster"),
            (pictures::Kind::Backdrop, title, &art.backdrop, "backdrop"),
            (pictures::Kind::Logo, title, &art.logo, "logo"),
        ]
        .into_iter()
        .filter_map(|(kind, of, version, file)| Some((kind, of, version.as_deref()?, file)))
        .chain(still.map(|still| (pictures::Kind::Still, &*self.video, &**still, "still")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// For its turn, or for the server.
    Waiting,
    /// The part that is here, from 0 to 1.
    Copying(f64),
    Done,
    /// The console has no room for it.
    NoRoom,
    /// The server has it no more.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Pending,
    Done,
    NoRoom,
    Gone,
}

#[derive(Debug, Clone)]
struct Download {
    about: About,
    stage: Stage,
    /// In bytes.
    received: u64,
}

/// A video to play without the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    pub file: PathBuf,
    pub subtitles: Vec<SubtitlesFile>,
    pub course: Course,
}

#[derive(Default)]
struct State {
    /// Whose downloads these are.
    account: Option<Account>,
    /// The next to copy first.
    downloads: Vec<Download>,
    /// The video that is being copied.
    current: Option<String>,
    /// The server is left to the video that plays.
    is_held: bool,
    /// The last attempt failed: the next one is not before.
    rest_until: Option<Instant>,
    is_closed: bool,
}

struct Shared {
    state: Mutex<State>,
    /// There may be something to copy, or no more.
    changed: Condvar,
    report: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Downloads {
    /// Has a directory for each viewer.
    directory: PathBuf,
    shared: Arc<Shared>,
    /// Writes and removes on the disk what is not being copied.
    keeper: Arc<Worker>,
}

impl Downloads {
    /// Calls `report`, from any thread, when what is told here has changed.
    pub fn new(directory: PathBuf, report: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let new = Self {
            directory,
            shared: Arc::new(Shared {
                state: Mutex::default(),
                changed: Condvar::new(),
                report: Box::new(report),
            }),
            keeper: Arc::new(Worker::new("downloads")?),
        };
        let copier = Copier {
            directory: new.directory.clone(),
            shared: Arc::clone(&new.shared),
            keeper: Arc::clone(&new.keeper),
        };
        thread::Builder::new()
            .name("copier".into())
            .spawn(move || copier.work())?;
        Ok(new)
    }

    /// Tells of the downloads of this viewer, once they are read, and goes on
    /// with those that are not whole.
    pub fn be(&self, account: Option<Account>) {
        let mut state = self.shared.state();
        state.account.clone_from(&account);
        state.downloads.clear();
        state.rest_until = None;
        drop(state);
        let Some(account) = account else {
            return;
        };
        let viewer = account.session.viewer;
        let directory = self.directory.join(&viewer);
        let shared = Arc::clone(&self.shared);
        self.keeper.run(move || {
            let mut kept = read(&directory);
            let mut state = shared.state();
            if !state.is_of(&viewer) {
                return;
            }
            kept.retain(|it| state.find(&it.about.video).is_none());
            kept.append(&mut state.downloads);
            kept.sort_by_key(|it| it.about.asked);
            state.downloads = kept;
            drop(state);
            shared.changed.notify_all();
            (shared.report)();
        });
    }

    /// Copies a film, or an episode of a series.
    pub fn add(&self, title: Title, video: String, episode: Option<EpisodeVideo>) {
        let about = About {
            video,
            title,
            episode,
            asked: Timestamp::now(),
            size: None,
            version: None,
            is_ready: false,
            subtitles: Vec::new(),
            intro: None,
            credits: None,
        };
        let mut state = self.shared.state();
        let Some(viewer) = state.viewer() else {
            return;
        };
        let Some(directory) = directory_of(&self.directory, viewer, &about.video) else {
            warn!("a video has no proper name");
            return;
        };
        if state.find(&about.video).is_some() {
            return;
        }
        state.downloads.push(Download {
            about: about.clone(),
            stage: Stage::Pending,
            received: 0,
        });
        drop(state);
        self.keeper.run(move || {
            if let Err(error) = files::keep(&directory.join(ABOUT), &about) {
                warn!(%error, "a download will be forgotten");
            }
        });
        self.shared.changed.notify_all();
    }

    pub fn remove(&self, video: &str) {
        let mut state = self.shared.state();
        state.downloads.retain(|it| it.about.video != video);
        // There may be enough now.
        for download in &mut state.downloads {
            if download.stage == Stage::NoRoom {
                download.stage = Stage::Pending;
            }
        }
        if state.current.as_deref() != Some(video)
            && let Some(viewer) = state.viewer()
            && let Some(directory) = directory_of(&self.directory, viewer, video)
        {
            self.keeper.run(move || remove(&directory));
        }
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Nothing is copied while the server gives a video to watch.
    pub fn hold(&self, is_held: bool) {
        self.shared.state().is_held = is_held;
        self.shared.changed.notify_all();
    }

    /// The server is back.
    pub fn resume(&self) {
        self.shared.state().rest_until = None;
        self.shared.changed.notify_all();
    }

    pub fn progress(&self, video: &str) -> Option<Progress> {
        let state = self.shared.state();
        let download = state.find(video)?;
        Some(match download.stage {
            Stage::Done => Progress::Done,
            Stage::NoRoom => Progress::NoRoom,
            Stage::Gone => Progress::Gone,
            Stage::Pending => match download.about.size {
                Some(size) if state.current.as_deref() == Some(video) => {
                    Progress::Copying(download.received as f64 / size.max(1) as f64)
                }
                _ => Progress::Waiting,
            },
        })
    }

    /// In bytes, once it is known.
    pub fn size(&self, video: &str) -> Option<u64> {
        self.shared.state().find(video)?.about.size
    }

    /// The video of a film that was asked for: it may not be the one that the
    /// server would play now, when it has several.
    pub fn of_film(&self, title: &str) -> Option<String> {
        let state = self.shared.state();
        let mut films = state
            .downloads
            .iter()
            .filter(|it| it.about.episode.is_none());
        let film = films.find(|it| it.about.title.id == title)?;
        Some(film.about.video.clone())
    }

    /// `None` until it is whole.
    pub fn local(&self, video: &str) -> Option<Local> {
        let state = self.shared.state();
        let about = &state.done().find(|it| it.about.video == video)?.about;
        let directory = directory_of(&self.directory, state.viewer()?, video)?;
        let subtitles = about.subtitles.iter().map(|file| SubtitlesFile {
            location: directory
                .join(&file.location)
                .to_string_lossy()
                .into_owned(),
            ..file.clone()
        });
        Some(Local {
            subtitles: subtitles.collect(),
            course: Course {
                intro: about.intro.clone(),
                credits: about.credits,
                next: None,
            },
            file: directory.join(FILM),
        })
    }

    /// Whether nothing can be watched without the server.
    pub fn is_empty(&self) -> bool {
        self.shared.state().done().next().is_none()
    }

    /// The videos that are whole.
    pub fn done(&self) -> Vec<String> {
        let state = self.shared.state();
        state.done().map(|it| it.about.video.clone()).collect()
    }

    /// Their pictures.
    pub fn gallery(&self) -> Gallery {
        let state = self.shared.state();
        let Some(viewer) = state.viewer() else {
            return Gallery::new();
        };
        state
            .done()
            .filter_map(|it| {
                let directory = directory_of(&self.directory, viewer, &it.about.video)?;
                Some((&it.about, directory))
            })
            .flat_map(|(about, directory)| {
                about.pictures().map(move |(kind, of, version, file)| {
                    let art = Art::of_server(directory.join(file), version.to_owned());
                    ((kind, of.to_owned()), art)
                })
            })
            .collect()
    }

    /// What can be watched without the server, which gave `known` before.
    pub fn library(&self, known: &Library) -> Library {
        let state = self.shared.state();
        let mut library = Library {
            channels: Some(Vec::new()),
            viewer: known.viewer.clone(),
            ..Library::default()
        };
        let mut titles = HashSet::new();
        for Download { about, .. } in state.done() {
            let id = about.title.id.as_str();
            if titles.insert(id) {
                let title = known.title(id).unwrap_or(&about.title);
                library.titles.push(title.clone());
            }
            if let Some(episode) = &about.episode {
                let mut read = known.episodes(id).iter();
                let read = read.find(|it| it.video == episode.video);
                let episodes = library.episodes.entry(id.to_owned()).or_default();
                episodes.push(read.unwrap_or(episode).clone());
            }
        }
        library.titles.sort_by_cached_key(|it| sort_key(&it.name));
        for episodes in library.episodes.values_mut() {
            library::sort_episodes(episodes);
        }
        let is_here = |started: &&library::Started| {
            state
                .done()
                .any(|Download { about, .. }| match &about.episode {
                    Some(episode) => episode.video == started.video,
                    None => about.title.id == started.title,
                })
        };
        library.started = known.started.iter().filter(is_here).cloned().collect();
        mark(&mut library, &state);
        library
    }

    /// Tells which titles are here, and adds what the server has no more.
    pub fn complete(&self, library: &mut Library) {
        let state = self.shared.state();
        let mut alone = Library::default();
        for Download { about, .. } in state.done() {
            let id = about.title.id.as_str();
            let is_known = library.title(id).is_some();
            if !is_known && alone.title(id).is_none() {
                alone.titles.push(about.title.clone());
            }
            let Some(episode) = &about.episode else {
                continue;
            };
            let episodes = if is_known {
                // Those that were never read will come from the server.
                library.episodes.get_mut(id)
            } else {
                Some(alone.episodes.entry(id.to_owned()).or_default())
            };
            if let Some(episodes) = episodes
                && episodes.iter().all(|it| it.video != episode.video)
            {
                episodes.push(episode.clone());
                library::sort_episodes(episodes);
            }
        }
        alone.titles.sort_by_cached_key(|it| sort_key(&it.name));
        library.join(alone);
        mark(library, &state);
    }
}

impl Drop for Downloads {
    fn drop(&mut self) {
        self.shared.state().is_closed = true;
        self.shared.changed.notify_all();
    }
}

impl State {
    fn viewer(&self) -> Option<&str> {
        Some(&self.account.as_ref()?.session.viewer)
    }

    fn is_of(&self, viewer: &str) -> bool {
        self.viewer() == Some(viewer)
    }

    fn find(&self, video: &str) -> Option<&Download> {
        self.downloads.iter().find(|it| it.about.video == video)
    }

    fn find_mut(&mut self, video: &str) -> Option<&mut Download> {
        self.downloads.iter_mut().find(|it| it.about.video == video)
    }

    fn put_last(&mut self, video: &str) {
        self.downloads.sort_by_key(|it| it.about.video == video);
    }

    fn done(&self) -> impl Iterator<Item = &Download> {
        self.downloads.iter().filter(|it| it.stage == Stage::Done)
    }
}

fn mark(library: &mut Library, state: &State) {
    let here: HashSet<_> = state.done().map(|it| it.about.title.id.as_str()).collect();
    for title in &mut library.titles {
        title.is_downloaded = here.contains(title.id.as_str());
    }
}

/// The names come from the server, and must not lead out of the directory.
fn directory_of(directory: &Path, viewer: &str, video: &str) -> Option<PathBuf> {
    let is_proper = |name: &str| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    (is_proper(viewer) && is_proper(video)).then(|| directory.join(viewer).join(video))
}

/// The downloads of a viewer, as they were left.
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
    let directories = entries.flatten().map(|entry| entry.path());
    directories
        .filter_map(|directory| match read_one(&directory) {
            Ok(download) => download,
            Err(error) => {
                warn!(%error, "a download is not read");
                None
            }
        })
        .collect()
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
    }))
}

fn remove(directory: &Path) {
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            warn!(%error, "a download is not removed");
        }
        _ => {}
    }
}
