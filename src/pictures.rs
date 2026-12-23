//! The posters, backdrops and logos, kept on the disk once they are read, so
//! that they are there at once, and without the server.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use tracing::warn;

use crate::files;
use crate::jellyfin::{self, Server};
use crate::library::Library;

/// The server that the pictures are on, which may change; `None` until one is
/// linked.
pub type Origin = Arc<Mutex<Option<Server>>>;

/// How the files of each format begin.
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];
const PNG: &[u8] = b"\x89PNG\r\n\x1A\n";
const GIF: &[u8] = b"GIF8";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    #[error("the picture is not on the disk: {0}")]
    Disk(#[from] io::Error),
    #[error("the picture has no proper name")]
    Name,
    #[error("the server gave something else than a picture")]
    NotPicture,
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
    /// The names come from the server, and must not lead out of the directory.
    fn file(&self, directory: &Path) -> Result<PathBuf, Error> {
        let proper = |name: &str| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if !proper(&self.of) || !proper(&self.version) {
            return Err(Error::Name);
        }
        Ok(directory.join(self.to_string()))
    }
}

/// The file of a picture, read from the server the first time: a JPEG, a PNG,
/// or a GIF, which the server gives as it is.
pub fn read(picture: &Picture, directory: &Path, server: &Server) -> Result<Vec<u8>, Error> {
    let file = picture.file(directory)?;
    match fs::read(&file) {
        Ok(kept) => Ok(kept),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let read = server.picture(picture)?;
            if !is_picture(&read) {
                return Err(Error::NotPicture);
            }
            if let Err(error) = files::replace(&file, &read) {
                warn!(%error, "a picture is not kept");
            }
            Ok(read)
        }
        Err(error) => Err(error.into()),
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

/// Removes the pictures that the library has no more, or in another version.
pub fn tidy(directory: &Path, library: &Library) -> io::Result<()> {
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
        let server = Server::new("http://127.0.0.1:9", "device");
        assert!(matches!(
            read(&picture("film"), directory.path(), &server),
            Err(Error::Server(_))
        ));
        files::replace(&picture("film").file(directory.path())?, b"JPEG")?;
        assert_eq!(read(&picture("film"), directory.path(), &server)?, b"JPEG");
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
        assert!(file(&picture("film"))?.exists());
        assert!(file(&still)?.exists());
        assert!(!file(&old)?.exists());
        assert!(!file(&picture("gone"))?.exists());
        Ok(())
    }

    #[test]
    fn a_picture_stays_in_its_directory() {
        let server = Server::new("http://127.0.0.1:9", "device");
        for name in ["", "../film", "/etc/film", "a/b"] {
            assert!(matches!(
                read(&picture(name), Path::new("/tmp"), &server),
                Err(Error::Name)
            ));
        }
    }
}
