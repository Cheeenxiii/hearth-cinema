//! The files that an application keeps for the user who runs it.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempfile::NamedTempFile;

/// Where an application keeps what must last. `None` without a home.
pub fn state(application: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    let state = directory("LOCALAPPDATA", "AppData\\Local");
    #[cfg(not(windows))]
    let state = directory("XDG_STATE_HOME", ".local/state");
    Some(state?.join(application))
}

/// Where an application keeps the copies that the user asked for. `None` without
/// a home.
pub fn data(application: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(state(application)?.join("data"));
    #[cfg(not(windows))]
    Some(directory("XDG_DATA_HOME", ".local/share")?.join(application))
}

/// Where an application keeps what it can find again. `None` without a home.
pub fn cache(application: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(state(application)?.join("cache"));
    #[cfg(not(windows))]
    Some(directory("XDG_CACHE_HOME", ".cache")?.join(application))
}

fn directory(variable: &str, usual: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(usual)))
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
pub fn replace(file: &Path, mut content: &[u8]) -> io::Result<()> {
    let directory = file.parent().unwrap_or(Path::new("."));
    copy(directory, &mut content)?.persist(file)?;
    Ok(())
}

/// Copies this to a file that goes away unless it takes the place of another.
pub fn copy(directory: &Path, content: &mut dyn Read) -> io::Result<NamedTempFile> {
    fs::create_dir_all(directory)?;
    let mut new = NamedTempFile::new_in(directory)?;
    io::copy(content, &mut new)?;
    new.as_file().sync_all()?;
    Ok(new)
}
