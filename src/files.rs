//! The files that the application keeps for the user who runs it.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempfile::NamedTempFile;

const DIRECTORY: &str = "hearth-cinema";

/// Where the files are.
#[derive(Debug, Clone)]
pub struct Directories {
    /// What must last.
    pub state: PathBuf,
    /// What can be read again, from the server or from the drives.
    pub cache: PathBuf,
}

impl Directories {
    /// `None` without a home.
    #[cfg(windows)]
    pub fn of_the_user() -> Option<Self> {
        let state = directory("LOCALAPPDATA", "AppData\\Local")?;
        Some(Self {
            cache: state.join("cache"),
            state,
        })
    }

    /// `None` without a home.
    #[cfg(not(windows))]
    pub fn of_the_user() -> Option<Self> {
        Some(Self {
            state: directory("XDG_STATE_HOME", ".local/state")?,
            cache: directory("XDG_CACHE_HOME", ".cache")?,
        })
    }

    /// The file of the [`Account`](crate::account::Account).
    pub fn account(&self) -> PathBuf {
        self.state.join("account.json")
    }

    /// What was copied from the server.
    pub fn downloads(&self) -> PathBuf {
        self.state.join("films")
    }

    /// The pictures of the server.
    pub fn pictures(&self) -> PathBuf {
        self.cache.join("pictures")
    }

    /// The pictures made from the films of the drives.
    pub fn pictures_of_drives(&self) -> PathBuf {
        self.cache.join("drive-pictures")
    }
}

fn directory(variable: &str, usual: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(usual)))
        .map(|directory| directory.join(DIRECTORY))
}

/// What a file holds, as [`keep`] wrote it; `None` when there is none.
pub fn read<T: DeserializeOwned>(file: &Path) -> io::Result<Option<T>> {
    match fs::read(file) {
        Ok(kept) => Ok(Some(serde_json::from_slice(&kept)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn keep(file: &Path, content: &impl Serialize) -> io::Result<()> {
    replace(file, &serde_json::to_vec(content)?)
}

/// Replaces a file at once, so that it is never half written. Only its owner
/// reads it.
pub fn replace(file: &Path, content: &[u8]) -> io::Result<()> {
    let directory = file.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(directory)?;
    let mut new = NamedTempFile::new_in(directory)?;
    new.write_all(content)?;
    new.as_file().sync_all()?;
    new.persist(file)?;
    Ok(())
}
