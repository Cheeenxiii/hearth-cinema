//! The posters, backdrops and logos, kept on the disk once they are read, so
//! that they are there at once, and without the server.

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use hearth_kit::files;
use tracing::warn;

use crate::artwork::{self, Art, Gallery};
use crate::jellyfin::{self, Server};
use crate::library::Library;

/// Where the pictures are, which may change.
#[derive(Debug, Clone, Default)]
pub struct Origins {
    /// `None` until one is linked.
    pub server: Option<Server>,
    pub drives: Arc<Gallery>,
    /// Of what is on the server, from its copies here.
    pub copied: Gallery,
}

pub type SharedOrigins = Arc<Mutex<Origins>>;

#[derive(Debug, Clone)]
pub enum Origin {
    Server(Server),
    /// On a drive, or on the console.
    Disk(Art),
}

/// The pictures of the server, and those of the drives, take this many bytes at
/// most. Those of the drives that are plugged in all stay.
const MOST: u64 = 512 << 20;

/// The widths that pictures are asked for and kept at, in pixels: one file then
/// serves all the pages that show the picture at nearly the same size.
const WIDTHS: [u32; 11] = [120, 240, 360, 480, 640, 960, 1280, 1920, 2560, 3200, 3840];

/// How the files of each format begin.
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];
const PNG: &[u8] = b"\x89PNG\r\n\x1A\n";
const GIF: &[u8] = b"GIF8";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Upright, of a film or a series.
    Poster,
    Backdrop,
    Logo,
    /// Of an episode.
    Still,
    /// The logo of a channel.
    Channel,
    /// Of what a channel shows.
    Programme,
    /// Of the viewer, in the size that the server has.
    Viewer,
}

/// A version of a picture, at a width in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: Kind,
    /// The title, the episode or the viewer.
    pub of: String,
    pub version: String,
    pub width: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Server(#[from] jellyfin::Error),
    #[error(transparent)]
    Art(#[from] artwork::Error),
    #[error("the picture is not on the disk: {0}")]
    Disk(#[from] io::Error),
    #[error("the picture has no proper name")]
    Name,
    #[error("something else than a picture was given")]
    NotPicture,
}

impl Error {
    /// Whether the picture can be there once the server is back.
    pub fn is_absence(&self) -> bool {
        matches!(self, Self::Server(error) if error.is_absence())
    }
}

/// As in the address of the picture in the view.
impl fmt::Display for Picture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = prefix(self.kind, &self.of, &self.version);
        write!(formatter, "{prefix}-{}", self.width)
    }
}

impl FromStr for Picture {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        let mut parts = name.rsplitn(4, '-');
        let mut part = || parts.next().ok_or(Error::Name);
        let width = part()?.parse().map_err(|_| Error::Name)?;
        let version = part()?.to_owned();
        let kind = match part()? {
            "Poster" => Kind::Poster,
            "Backdrop" => Kind::Backdrop,
            "Logo" => Kind::Logo,
            "Still" => Kind::Still,
            "Channel" => Kind::Channel,
            "Programme" => Kind::Programme,
            "Viewer" => Kind::Viewer,
            _ => return Err(Error::Name),
        };
        Ok(Self {
            kind,
            of: part()?.to_owned(),
            version,
            width,
        })
    }
}

impl Picture {
    /// The one that is kept, at least as wide.
    fn kept(&self) -> Self {
        let width = WIDTHS.into_iter().find(|&width| width >= self.width);
        Self {
            width: width.unwrap_or(self.width),
            ..self.clone()
        }
    }

    /// The names come from the server, and must not lead out of the directory.
    fn file(&self, directory: &Path) -> Result<PathBuf, Error> {
        let proper = |name: &str| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if !proper(&self.of) || !proper(&self.version) {
            return Err(Error::Name);
        }
        Ok(directory.join(self.kept().to_string()))
    }
}

impl Origins {
    /// Where a picture is; `None` when nothing can give it.
    pub fn of(&self, picture: &Picture) -> Option<Origin> {
        let key = (picture.kind, picture.of.clone());
        let is_same = |art: &&Art| art.version() == picture.version;
        let copied = || self.copied.get(&key).filter(is_same);
        let art = self.drives.get(&key).or_else(copied);
        art.cloned()
            .map(Origin::Disk)
            .or_else(|| self.server.clone().map(Origin::Server))
    }
}

/// The file of a picture that was read before.
pub fn kept(picture: &Picture, directory: &Path) -> Result<Option<Vec<u8>>, Error> {
    match fs::read(picture.file(directory)?) {
        Ok(kept) => Ok(Some(kept)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The file of a picture, a JPEG, a PNG, or a GIF, which is then kept in
/// `directory`, if any. It may be wider than was asked.
pub fn read(
    picture: &Picture,
    origin: &Origin,
    directory: Option<&Path>,
) -> Result<Vec<u8>, Error> {
    let read = match origin {
        Origin::Server(server) => server.picture(&picture.kept())?,
        Origin::Disk(art) => art.read(picture.kept().width)?,
    };
    if !is_picture(&read) {
        return Err(Error::NotPicture);
    }
    if let Some(directory) = directory
        && let Err(error) = files::replace(&picture.file(directory)?, &read)
    {
        warn!(%error, "a picture is not kept");
    }
    Ok(read)
}

/// Reads the pictures that were `missed` while the server was away, one after the
/// other and one `every` so often, until one is there: then calls `back`, since
/// the others can be too. `read` gives `None` for one that has no origin any more.
/// Returns once nothing can be missed.
pub fn wait_for_missing<T>(
    missed: &Receiver<Picture>,
    every: Duration,
    read: impl Fn(&Picture) -> Option<Result<T, Error>>,
    back: impl Fn(),
) {
    while let Ok(first) = missed.recv() {
        let mut missing = VecDeque::from([first]);
        while let Some(picture) = missing.pop_front() {
            let next_try = Instant::now() + every;
            loop {
                match missed.recv_timeout(next_try.saturating_duration_since(Instant::now())) {
                    Ok(other) if !missing.contains(&other) => missing.push_back(other),
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            match read(&picture) {
                Some(Ok(_)) => {
                    missing.clear();
                    back();
                }
                Some(Err(error)) if error.is_absence() => missing.push_back(picture),
                // It is not the server that it lacks.
                _ => {}
            }
        }
    }
}

fn is_picture(content: &[u8]) -> bool {
    [JPEG, PNG, GIF]
        .iter()
        .any(|format| content.starts_with(format))
}

/// Removes what was being written when the application last closed. To call
/// before any picture is read.
pub fn clear_unfinished(directory: &Path) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_name().to_string_lossy().contains('-') {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Removes the pictures that the library has no more, or in another version, and
/// the oldest of the others when there are too many.
pub fn tidy(directory: &Path, library: &Library) -> io::Result<()> {
    tidy_to(MOST, directory, library)
}

fn tidy_to(most: u64, directory: &Path, library: &Library) -> io::Result<()> {
    let known: HashSet<_> = pictures_of(library)
        .map(|(kind, of, version)| prefix(kind, of, version))
        .collect();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        // A name without a dash is that of a picture being written.
        let gone = name
            .to_str()
            .and_then(|name| name.rsplit_once('-'))
            .is_some_and(|(prefix, _)| !known.contains(prefix));
        if gone {
            fs::remove_file(entry.path())?;
        }
    }
    trim_to(most, directory, |_| false)
}

/// Removes the oldest pictures of the drives that are not plugged in, when there
/// are too many.
pub fn trim(directory: &Path, plugged: &Gallery) -> io::Result<()> {
    let is_plugged = |picture: Picture| plugged.contains_key(&(picture.kind, picture.of));
    trim_to(MOST, directory, is_plugged)
}

fn trim_to(most: u64, directory: &Path, stays: impl Fn(Picture) -> bool) -> io::Result<()> {
    let entries = match fs::read_dir(directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    let mut total = 0;
    let mut others = Vec::new();
    for entry in entries {
        let entry = entry?;
        let about = match entry.metadata() {
            // One that was being written now has its own name.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            about => about?,
        };
        total += about.len();
        // A name that is not that of a picture is that of one being written.
        let name = entry.file_name();
        let picture = name.to_str().and_then(|name| name.parse::<Picture>().ok());
        if picture.as_ref().is_some_and(|it| it.kept() != *it) {
            // Nothing asks for this width any more.
            fs::remove_file(entry.path())?;
            total -= about.len();
            continue;
        }
        if picture.is_some_and(|picture| !stays(picture)) {
            let written = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            others.push((written, about.len(), entry.path()));
        }
    }
    others.sort();
    for (_, size, path) in others {
        if total <= most {
            break;
        }
        fs::remove_file(path)?;
        total -= size;
    }
    Ok(())
}

fn pictures_of(library: &Library) -> impl Iterator<Item = (Kind, &str, &str)> {
    let titles = library.titles.iter().flat_map(|title| {
        let pictures = &title.pictures;
        [
            (Kind::Poster, &pictures.poster),
            (Kind::Backdrop, &pictures.backdrop),
            (Kind::Logo, &pictures.logo),
        ]
        .into_iter()
        .filter_map(|(kind, version)| Some((kind, title.id.as_str(), version.as_deref()?)))
    });
    let stills = library.started.iter().filter_map(|started| {
        let still = started.episode.as_ref()?.still.as_deref()?;
        Some((Kind::Still, started.video.as_str(), still))
    });
    let episodes = library.episodes.values().flatten().filter_map(|video| {
        let still = video.episode.still.as_deref()?;
        Some((Kind::Still, video.video.as_str(), still))
    });
    let viewer = library.viewer.picture.as_deref();
    let viewer = viewer.map(|version| (Kind::Viewer, library.viewer.id.as_str(), version));
    let channels = library.channels.iter().flatten().filter_map(|channel| {
        let logo = channel.logo.as_deref()?;
        Some((Kind::Channel, channel.id.as_str(), logo))
    });
    let pictures = titles.chain(stills).chain(episodes);
    pictures.chain(channels).chain(viewer)
}

/// How the name of a picture begins, whatever its width.
pub fn prefix(kind: Kind, of: &str, version: &str) -> String {
    format!("{of}-{kind:?}-{version}")
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::mpsc;

    use super::*;

    fn picture(of: &str) -> Picture {
        Picture {
            kind: Kind::Poster,
            of: of.to_owned(),
            version: "1f".to_owned(),
            width: 300,
        }
    }

    #[test]
    fn a_picture_is_known_by_its_name() -> Result<(), Error> {
        let picture = picture("8e45f527-6b68");
        assert_eq!(picture.to_string().parse::<Picture>()?, picture);
        assert!("film-Poster-1f".parse::<Picture>().is_err());
        Ok(())
    }

    #[test]
    fn a_picture_kept_needs_no_server() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let film = picture("film");
        assert_eq!(kept(&film, directory.path())?, None);
        let server = Origin::Server(Server::new("http://127.0.0.1:9", "device"));
        assert!(matches!(
            read(&film, &server, Some(directory.path())),
            Err(Error::Server(_))
        ));
        files::replace(&film.file(directory.path())?, b"JPEG")?;
        assert_eq!(kept(&film, directory.path())?, Some(b"JPEG".to_vec()));
        Ok(())
    }

    #[test]
    fn a_picture_serves_the_sizes_near_its_own() -> Result<(), Error> {
        let directory = Path::new("/");
        let of_width = |width| {
            let of = Picture {
                width,
                ..picture("film")
            };
            of.file(directory)
        };
        assert_eq!(of_width(326)?, of_width(341)?);
        assert_eq!(of_width(360)?, Path::new("/film-Poster-1f-360"));
        assert_eq!(of_width(361)?, Path::new("/film-Poster-1f-480"));
        assert_eq!(of_width(5000)?, Path::new("/film-Poster-1f-5000"));
        Ok(())
    }

    #[test]
    fn missing_pictures_come_back_with_the_server() -> Result<(), Box<dyn std::error::Error>> {
        let away = || Error::Server(jellyfin::Error::Starting);
        let (tries, returns) = (Cell::new(0), Cell::new(0));
        let (missed, missing) = mpsc::channel();
        for of in ["gone", "film", "series"] {
            missed.send(picture(of))?;
        }
        let missed = Cell::new(Some(missed));
        let read = |picture: &Picture| {
            tries.set(tries.get() + 1);
            match picture.of.as_str() {
                "gone" => Some(Err(Error::Server(jellyfin::Error::Missing))),
                _ if tries.get() < 6 => Some(Err(away())),
                _ => Some(Ok(())),
            }
        };
        let back = || {
            returns.set(returns.get() + 1);
            drop(missed.take());
        };
        wait_for_missing(&missing, Duration::from_millis(1), read, back);
        assert_eq!((tries.get(), returns.get()), (6, 1));
        Ok(())
    }

    #[test]
    fn only_the_pictures_of_the_library_are_kept() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let old = Picture {
            version: "0a".to_owned(),
            ..picture("film")
        };
        let file = |picture: &Picture| picture.file(directory.path());
        let still = Picture {
            kind: Kind::Still,
            ..picture("episode")
        };
        for picture in [&picture("film"), &old, &picture("gone"), &still] {
            files::replace(&file(picture)?, b"JPEG")?;
        }
        // Of a version that kept each width.
        let useless = directory.path().join("film-Poster-1f-326");
        fs::write(&useless, b"JPEG")?;
        let library: Library = serde_json::from_value(serde_json::json!({
            "titles": [{
                "id": "film", "kind": "Film", "name": "", "synopsis": "", "genres": [],
                "watched": "Never", "pictures": { "poster": "1f" },
            }],
            "started": [],
            "episodes": { "film": [{
                "video": "episode", "synopsis": "", "position": 0.0, "watched": false,
                "episode": { "name": "", "still": "1f" },
            }] },
        }))?;
        let unfinished = directory.path().join(".tmp1a2b3c");
        fs::write(&unfinished, b"JP")?;
        tidy(directory.path(), &library)?;
        assert!(unfinished.exists());
        clear_unfinished(directory.path())?;
        assert!(!unfinished.exists());
        assert!(!useless.exists());
        assert!(file(&picture("film"))?.exists());
        assert!(file(&still)?.exists());
        assert!(!file(&old)?.exists());
        assert!(!file(&picture("gone"))?.exists());
        tidy_to(5, directory.path(), &library)?;
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn the_oldest_pictures_of_the_other_drives_go_first() -> Result<(), Box<dyn std::error::Error>>
    {
        let directory = tempfile::tempdir()?;
        let write = |of: &str, second: u64| -> Result<PathBuf, Box<dyn std::error::Error>> {
            let path = picture(of).file(directory.path())?;
            files::replace(&path, b"0123456789")?;
            let written = SystemTime::UNIX_EPOCH + Duration::from_secs(second);
            fs::File::options()
                .write(true)
                .open(&path)?
                .set_modified(written)?;
            Ok(path)
        };
        let (plugged, old, new) = (write("plugged", 1)?, write("old", 2)?, write("new", 3)?);
        let is_plugged = |picture: Picture| picture.of == "plugged";
        trim_to(30, directory.path(), is_plugged)?;
        assert!(old.exists());
        trim_to(20, directory.path(), is_plugged)?;
        assert!(!old.exists() && new.exists());
        trim_to(0, directory.path(), is_plugged)?;
        assert!(!new.exists() && plugged.exists());
        Ok(())
    }

    #[test]
    fn a_picture_stays_in_its_directory() {
        for name in ["", "../film", "/etc/film", "a/b"] {
            assert!(matches!(
                kept(&picture(name), Path::new("/tmp")),
                Err(Error::Name)
            ));
        }
    }
}
