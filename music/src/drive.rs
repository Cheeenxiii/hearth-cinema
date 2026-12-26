//! The music on the drives plugged into the console, told by what is written in
//! its files, or else by their names.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use tracing::warn;
use uuid::Uuid;

use crate::library::Song;
use crate::lyrics::Lyrics;
use crate::tags::{self, Tags};

const MUSIC: [&str; 14] = [
    "aac", "aif", "aiff", "ape", "flac", "m4a", "mp3", "mpc", "oga", "ogg", "opus", "spx", "wav",
    "wv",
];
/// The pictures of an album beside its songs, the best first.
const COVERS: [&str; 4] = ["cover", "folder", "front", "album"];
const PICTURES: [&str; 3] = ["jpg", "jpeg", "png"];
/// Directories of Windows, whose files the listener does not see.
const HIDDEN: [&str; 2] = ["$recycle.bin", "system volume information"];
/// Deeper than any collection is sorted.
const DEEPEST: usize = 8;
/// More than a drive is expected to hold.
const MOST_SONGS: usize = 100_000;
/// Larger than any picture of an album, in bytes.
const LARGEST_COVER: u64 = 32 << 20;
/// Larger than the words of any song, in bytes.
const LONGEST_WORDS: u64 = 1 << 20;
/// The identifiers of the songs of a drive are made from their paths in it.
const NAMESPACE: Uuid = Uuid::from_u128(0x2d0b_7a51_4c1e_4f0b_9a3a_5e0c_8f7d_1b64);

/// The file of a song on a drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// In UTF-8, which libmpv wants.
    pub path: PathBuf,
    /// In the drive.
    pub(crate) place: PathBuf,
    /// Made of its place and its size: the same on every console, and each time
    /// that the drive is plugged in.
    pub id: String,
    /// When its file was written, if the drive tells.
    pub written: Option<SystemTime>,
}

/// The songs of the drive mounted at `root`, by their names.
pub fn find(root: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    look_in(root, root, 0, &mut found);
    found.sort_by(|one, other| one.place.cmp(&other.place));
    found
}

fn look_in(root: &Path, directory: &Path, depth: usize, found: &mut Vec<Found>) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            warn!(%error, "a directory of the drive is not read");
            return;
        }
    };
    for entry in entries.flatten() {
        if found.len() == MOST_SONGS {
            warn!("the drive has more songs than are read");
            return;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|it| it.to_str()) else {
            continue;
        };
        // macOS writes a hidden file beside each other one.
        if name.starts_with('.') || HIDDEN.iter().any(|it| it.eq_ignore_ascii_case(name)) {
            continue;
        }
        // Links are not followed: they could lead out of the drive, or in circles.
        match entry.metadata() {
            Ok(about) if about.is_dir() && depth < DEEPEST => {
                look_in(root, &path, depth + 1, found);
            }
            Ok(about) if about.is_file() && has_extension(&path, &MUSIC) => {
                let place = path.strip_prefix(root).unwrap_or(&path).to_owned();
                let written = about.modified().ok();
                found.push(Found::new(path, place, about.len(), written));
            }
            Ok(_) => {}
            Err(error) => warn!(%error, "a file of the drive is not read"),
        }
    }
}

impl Found {
    pub(crate) fn new(
        path: PathBuf,
        place: PathBuf,
        size: u64,
        written: Option<SystemTime>,
    ) -> Self {
        let mut name = place.as_os_str().as_encoded_bytes().to_vec();
        name.extend(size.to_be_bytes());
        Self {
            path,
            place,
            id: Uuid::new_v5(&NAMESPACE, &name).to_string(),
            written,
        }
    }

    /// Reads the file. `None` when it only has the name of a song.
    pub fn read(&self) -> io::Result<Option<Song>> {
        Ok(tags::read(&self.path)?.map(|tags| self.song(tags)))
    }

    /// The picture of its album: the one in the file, or else the one beside it.
    pub fn cover(&self) -> io::Result<Option<Vec<u8>>> {
        if let Some(cover) = tags::cover(&self.path)? {
            return Ok(Some(cover));
        }
        self.cover_beside().map(fs::read).transpose()
    }

    /// The words beside the file, which are often timed, or else those in it.
    pub fn lyrics(&self) -> io::Result<Option<Lyrics>> {
        let beside = self.path.with_extension("lrc");
        let is_beside = beside
            .metadata()
            .is_ok_and(|it| it.is_file() && it.len() <= LONGEST_WORDS);
        let words = if is_beside {
            Some(decode(fs::read(beside)?))
        } else {
            tags::lyrics(&self.path)?
        };
        let lyrics = words.map(|words| Lyrics::parse(&words));
        Ok(lyrics.filter(|it| !it.lines().is_empty()))
    }

    fn cover_beside(&self) -> Option<PathBuf> {
        let directory = self.path.parent()?;
        let is_disc = directory
            .file_name()
            .is_some_and(|it| disc_of(&it.to_string_lossy()).is_some());
        let above = directory.parent().filter(|_| is_disc);
        cover_in(directory).or_else(|| cover_in(above?))
    }

    pub(crate) fn song(&self, tags: Tags) -> Song {
        let directories = self.directories();
        let (disc, shelf) = match directories.split_last() {
            Some((last, before)) if disc_of(last).is_some() => (disc_of(last), before),
            _ => (None, &*directories),
        };
        let stem = self.place.file_stem().unwrap_or_default().to_string_lossy();
        let (track, name) = split_track(&stem);
        // Without tags, music is sorted as `Artist/Album/01 Title`.
        let (album, artist) = match shelf {
            [.., artist, album] => (Some(album), Some(artist)),
            [album] => (Some(album), None),
            [] => (None, None),
        };
        let is_tagged = tags.title.is_some();
        let or_from_name = |tag: Option<String>, name: Option<&String>| {
            tag.or_else(|| name.filter(|_| !is_tagged).cloned())
        };
        Song {
            id: self.id.clone(),
            album: or_from_name(tags.album, album),
            artist: or_from_name(tags.artist, artist),
            album_artist: tags.album_artist,
            genre: tags.genre,
            disc: tags.disc.or(disc),
            track: tags.track.or(track.filter(|_| !is_tagged)),
            year: tags.year,
            length: tags.length,
            title: tags.title.unwrap_or_else(|| name.to_owned()),
            cover: None,
            shelf: shelf.join("/"),
        }
    }

    /// Those it is in, from the top of the drive.
    fn directories(&self) -> Vec<String> {
        let parent = self.place.parent().unwrap_or(Path::new(""));
        parent
            .components()
            .filter_map(|it| match it {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    }
}

fn cover_in(directory: &Path) -> Option<PathBuf> {
    let rank = |path: &Path| {
        let stem = path.file_stem()?.to_str()?.to_lowercase();
        COVERS.iter().position(|name| *name == stem)
    };
    fs::read_dir(directory)
        .ok()?
        .flatten()
        .filter(|entry| {
            entry
                .metadata()
                .is_ok_and(|it| it.is_file() && it.len() <= LARGEST_COVER)
        })
        .map(|entry| entry.path())
        .filter(|path| has_extension(path, &PICTURES))
        .filter_map(|path| Some((rank(&path)?, path)))
        .min()
        .map(|(_, path)| path)
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    let extension = path.extension().and_then(|it| it.to_str());
    extension.is_some_and(|it| extensions.iter().any(|one| one.eq_ignore_ascii_case(it)))
}

/// Reads a text in UTF-8, or else in Latin-1, where each byte is a character.
fn decode(text: Vec<u8>) -> String {
    String::from_utf8(text)
        .unwrap_or_else(|error| error.as_bytes().iter().copied().map(char::from).collect())
}

/// The number in the name of a directory such as `CD 1` or `Disc 2`.
fn disc_of(directory: &str) -> Option<u32> {
    let name = directory.to_lowercase();
    let number = ["cd", "disc", "disk", "disque"]
        .iter()
        .find_map(|it| name.strip_prefix(it))?;
    number.trim_matches([' ', '-', '_']).parse().ok()
}

/// The number at the start of a name such as `01 Title`, `01. Title` or
/// `01 - Title`, and the rest.
fn split_track(stem: &str) -> (Option<u32>, &str) {
    let end = stem.find(|it: char| !it.is_ascii_digit()).unwrap_or(0);
    let (number, rest) = stem.split_at(end);
    let name = rest.trim_start_matches([' ', '.', '-', '_']);
    // `1999` and `7empest` are titles.
    if (1..=3).contains(&end) && name.len() < rest.len() && !name.is_empty() {
        (number.parse().ok(), name)
    } else {
        (None, stem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song_at(place: &str, tags: Tags) -> Song {
        let found = Found {
            path: place.into(),
            place: place.into(),
            id: String::new(),
            written: None,
        };
        found.song(tags)
    }

    #[test]
    fn a_song_without_tags_is_told_by_its_place() {
        let song = song_at("Music/Ada/Tides/CD2/03 - Low Water.mp3", Tags::default());
        assert_eq!(song.title, "Low Water");
        assert_eq!(song.artist.as_deref(), Some("Ada"));
        assert_eq!(song.album.as_deref(), Some("Tides"));
        assert_eq!((song.disc, song.track), (Some(2), Some(3)));
        assert_eq!(song.shelf, "Music/Ada/Tides");
        let song = song_at("1999.mp3", Tags::default());
        assert_eq!((&*song.title, song.track), ("1999", None));
        assert_eq!((song.album, song.artist), (None, None));
    }

    #[test]
    fn a_song_with_tags_is_not_told_by_its_directory() {
        let tags = Tags {
            title: Some("Low Water".into()),
            ..Tags::default()
        };
        let song = song_at("Downloads/Various/x.mp3", tags);
        assert_eq!((song.album, song.artist), (None, None));
        let tags = Tags {
            title: Some("7 Rings".into()),
            ..Tags::default()
        };
        assert_eq!(song_at("7 Rings.mp3", tags).track, None);
    }

    #[test]
    fn words_are_read_in_the_encoding_they_were_written_in() {
        assert_eq!(decode("été".into()), "été");
        assert_eq!(decode(b"\xe9t\xe9".into()), "été");
    }
}
