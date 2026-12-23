//! The posters, backdrops and logos, kept on the disk once they are read, so
//! that they are there at once, and without the server.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::files;
use crate::jellyfin::{self, Server};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Upright, of a film or a series.
    Poster,
    Backdrop,
    Logo,
    /// Of an episode.
    Still,
}

/// A version of a picture, at a width in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: Kind,
    /// The title or the episode.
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
        let Self {
            kind,
            of,
            version,
            width,
        } = self;
        Ok(directory.join(format!("{of}-{kind:?}-{version}-{width}")))
    }
}

/// The file of a picture, a JPEG or a PNG, read from the server the first time.
pub fn read(picture: &Picture, directory: &Path, server: &Server) -> Result<Vec<u8>, Error> {
    let file = picture.file(directory)?;
    match fs::read(&file) {
        Ok(kept) => Ok(kept),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let read = server.picture(picture)?;
            files::replace(&file, &read)?;
            Ok(read)
        }
        Err(error) => Err(error.into()),
    }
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
