//! The songs that the device itself keeps, as its system knows them.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::Value;
use tracing::warn;

use crate::drive::Found;
use crate::library::Song;
use crate::tags::Tags;

/// What Android writes when nothing tells the artist.
const UNKNOWN: &str = "<unknown>";
/// The other applications keep there what they receive.
const APPLICATIONS: &str = "Android";

/// How to know the songs of the device.
#[derive(Debug, Clone, Copy)]
pub struct Device {
    /// All of them, for [`parse`]. `None` when its owner does not let the application
    /// know them.
    pub read: fn() -> Option<String>,
    /// The cover that it has for the song in this file, as wide as this at most.
    pub cover: fn(&Path, u32) -> Option<Vec<u8>>,
    /// Has the system ask them, or show them what they answered.
    pub ask: fn(),
}

/// How many times something has changed.
static CHANGES: Mutex<u64> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

/// The songs may not be the same any more, or whether they may be read.
pub fn tell_change() {
    *CHANGES.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    CHANGED.notify_all();
}

/// The changes that were heard of.
#[derive(Default)]
pub struct Changes(u64);

impl Changes {
    /// Waits for one that was not heard of.
    pub fn wait(&mut self) {
        let changes = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
        let changes = CHANGED.wait_while(changes, |changes| *changes == self.0);
        self.0 = *changes.unwrap_or_else(PoisonError::into_inner);
    }
}

/// A row of `MediaStore.Audio.Media`, by the names of its columns.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    #[serde(rename = "_data")]
    path: PathBuf,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    genre: Option<String>,
    /// That of the disc, in thousands, and that of the song.
    track: Option<u32>,
    year: Option<u32>,
    /// In milliseconds.
    duration: Option<u64>,
    #[serde(rename = "_size")]
    size: u64,
    /// In seconds since 1970.
    date_added: Option<u64>,
}

/// The songs that the device tells of.
pub fn parse(told: &str) -> serde_json::Result<Vec<(Song, Found)>> {
    let rows: Vec<Value> = serde_json::from_str(told)?;
    let entries = rows.into_iter().filter_map(|row| {
        serde_json::from_value::<Entry>(row)
            .inspect_err(|error| warn!(%error, "a song of the device is not known"))
            .ok()
    });
    Ok(entries.filter_map(Entry::song).collect())
}

impl Entry {
    fn song(self) -> Option<(Song, Found)> {
        let place = self.path.strip_prefix(storage_of(&self.path)).ok()?;
        if place.starts_with(APPLICATIONS) {
            return None;
        }
        let added = self.date_added.map(Duration::from_secs);
        let found = Found::new(
            self.path.clone(),
            place.to_owned(),
            self.size,
            added.map(|added| UNIX_EPOCH + added),
        );
        let song = found.song(self.tags(place));
        Some((song, found))
    }

    /// Android gives a song without tags the name of its file, and that of its directory
    /// for album.
    fn tags(&self, place: &Path) -> Tags {
        let length = Duration::from_millis(self.duration.unwrap_or_default());
        let is_named_by_file = place.file_stem().is_some_and(|it| *it == *self.title);
        let artist = text(self.artist.as_deref()).filter(|it| it != UNKNOWN);
        if is_named_by_file && artist.is_none() {
            return Tags {
                length,
                ..Tags::default()
            };
        }
        let number = |number: u32| (number > 0).then_some(number);
        let track = self.track.unwrap_or_default();
        Tags {
            title: Some(self.title.clone()),
            artist,
            album: text(self.album.as_deref()).filter(|it| !is_top(place, it)),
            album_artist: text(self.album_artist.as_deref()),
            genre: text(self.genre.as_deref()),
            disc: number(track / 1000),
            track: number(track % 1000),
            year: self.year.and_then(number),
            length,
        }
    }
}

fn text(text: Option<&str>) -> Option<String> {
    let text = text?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Whether the song is right in this directory, one of those that the device has for
/// everything, such as `Music` or `Download`.
fn is_top(place: &Path, directory: &str) -> bool {
    place.parent() == Some(Path::new(directory))
}

/// `/storage/emulated/0` for the device itself, and `/storage/` with its name for a card.
fn storage_of(path: &Path) -> PathBuf {
    let depth = if path.starts_with("/storage/emulated") {
        4
    } else {
        3
    };
    path.components().take(depth).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The songs of this row alone.
    fn only(row: &str) -> serde_json::Result<Vec<(Song, Found)>> {
        parse(&format!("[{{ {row} }}]"))
    }

    #[test]
    fn a_song_is_as_the_device_tells() -> serde_json::Result<()> {
        let songs = only(
            r#""_data": "/storage/emulated/0/Music/Tides/3.flac", "title": "Low Water",
            "artist": "Ada", "album": "Tides", "album_artist": "Ada & Ben", "genre": "Folk",
            "track": 2003, "year": 1999, "duration": 61500, "_size": 12, "date_added": 60"#,
        )?;
        let place = PathBuf::from("Music/Tides/3.flac");
        let written = UNIX_EPOCH + Duration::from_secs(60);
        let path = "/storage/emulated/0/Music/Tides/3.flac".into();
        let found = Found::new(path, place, 12, Some(written));
        let song = Song {
            id: found.id.clone(),
            title: "Low Water".to_owned(),
            artist: Some("Ada".to_owned()),
            album: Some("Tides".to_owned()),
            album_artist: Some("Ada & Ben".to_owned()),
            genre: Some("Folk".to_owned()),
            disc: Some(2),
            track: Some(3),
            year: Some(1999),
            length: Duration::from_millis(61_500),
            cover: None,
            shelf: "Music/Tides".to_owned(),
        };
        assert_eq!(songs, [(song, found)]);
        Ok(())
    }

    #[test]
    fn a_song_without_tags_is_told_by_its_place() -> serde_json::Result<()> {
        let songs = only(
            r#""_data": "/storage/emulated/0/Music/Ada/Tides/03 - Low Water.mp3",
            "title": "03 - Low Water", "artist": "<unknown>", "album": "Tides""#,
        )?;
        let [(song, _)] = &*songs else {
            panic!("{songs:?}");
        };
        assert_eq!((&*song.title, song.track), ("Low Water", Some(3)));
        assert_eq!(song.artist.as_deref(), Some("Ada"));
        assert_eq!(song.album.as_deref(), Some("Tides"));
        Ok(())
    }

    #[test]
    fn a_directory_for_everything_is_no_album() -> serde_json::Result<()> {
        let songs = only(
            r#""_data": "/storage/emulated/0/Download/x.mp3",
            "title": "Low Water", "artist": "Ada", "album": "Download""#,
        )?;
        let albums: Vec<_> = songs.iter().map(|(song, _)| &song.album).collect();
        assert_eq!(albums, [&None]);
        Ok(())
    }

    #[test]
    fn what_other_applications_receive_is_not_music() -> serde_json::Result<()> {
        let received = r#""_data": "/storage/emulated/0/Android/media/com.example/x.mp3""#;
        assert_eq!(only(received)?, []);
        Ok(())
    }

    #[test]
    fn a_row_that_makes_no_sense_does_not_hide_the_others() -> serde_json::Result<()> {
        let songs = parse(
            r#"[{ "_data": "/storage/emulated/0/x.mp3", "duration": -1 },
            { "_data": "/storage/emulated/0/y.mp3" }]"#,
        )?;
        assert_eq!(songs.len(), 1);
        Ok(())
    }

    #[test]
    fn a_song_of_a_card_is_the_same_as_on_a_drive() -> serde_json::Result<()> {
        let songs = only(r#""_data": "/storage/12AB-34CD/Music/x.mp3", "_size": 3"#)?;
        let on_drive = Found::new("/run/x.mp3".into(), "Music/x.mp3".into(), 3, None);
        let ids: Vec<_> = songs.iter().map(|(_, found)| &found.id).collect();
        assert_eq!(ids, [&on_drive.id]);
        Ok(())
    }
}
