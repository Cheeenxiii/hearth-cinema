//! Pictures kept in a directory, up to a number of bytes. A name without a dash is
//! that of a picture being written.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;
use std::time::SystemTime;

/// What becomes of a file when the directory is trimmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It counts, and is never removed.
    Stays,
    /// The oldest of these go when there are too many.
    MayGo,
    /// It goes, however much room there is.
    Goes,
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

/// Removes the oldest files until all of them take `most` bytes at most, as far
/// as `fate` lets them go.
pub fn trim(most: u64, directory: &Path, fate: impl Fn(&OsStr) -> Fate) -> io::Result<()> {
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
        match fate(&entry.file_name()) {
            Fate::Goes => {
                fs::remove_file(entry.path())?;
                continue;
            }
            Fate::MayGo => {
                let written = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                others.push((written, about.len(), entry.path()));
            }
            Fate::Stays => {}
        }
        total += about.len();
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
