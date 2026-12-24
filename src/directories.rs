//! Where the application keeps its files.

use std::path::PathBuf;

use hearth_kit::files;

const APPLICATION: &str = "hearth-cinema";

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
    pub fn of_the_user() -> Option<Self> {
        Some(Self {
            state: files::state(APPLICATION)?,
            cache: files::cache(APPLICATION)?,
        })
    }

    /// The file of the [`Account`](hearth_kit::jellyfin::account::Account).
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
