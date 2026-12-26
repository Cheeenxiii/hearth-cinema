//! Where the copies of a listener are on the disk.

use std::path::{Path, PathBuf};

use uuid::Uuid;

pub const ABOUT: &str = "about.json";
pub const SONG: &str = "song";
/// The song, until it is whole.
pub const PART: &str = "song.part";
pub const WORDS: &str = "words.json";

/// The directory of a listener. No name of the server is used there, as it could lead
/// out of it: each gives another one, which some disks do not take for the same as
/// one with other capitals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place(PathBuf);

impl Place {
    pub fn new(directory: &Path, listener: &str) -> Self {
        Self(directory.join(safe(listener.as_bytes())))
    }

    /// Has a directory for each song.
    pub fn songs(&self) -> PathBuf {
        self.0.join("songs")
    }

    pub fn song(&self, id: &str) -> PathBuf {
        self.songs().join(safe(id.as_bytes()))
    }

    pub fn covers(&self) -> PathBuf {
        self.0.join("covers")
    }

    pub fn cover(&self, file: &str) -> PathBuf {
        self.covers().join(file)
    }

    /// The songs that were asked for, in their order.
    pub fn asked(&self) -> PathBuf {
        self.0.join("asked.json")
    }

    pub fn playlists(&self) -> PathBuf {
        self.0.join("playlists.json")
    }
}

/// A name for a file, always the same for the same content.
pub fn safe(content: &[u8]) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, content).to_string()
}
