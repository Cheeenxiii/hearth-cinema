//! All that the listener has, ready to be shown and played.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::PathBuf;

use tracing::warn;

use crate::drive::{self, Found};
use crate::library::{ALBUMS_PER_ROW, Album, Artist, Clue, Library, Song};
use crate::track::{Source, Track};

#[derive(Default)]
pub struct Records {
    library: Library,
    artists: Vec<Artist>,
    /// The place of the album of each song, by the identifier of the song.
    places: HashMap<String, usize>,
    /// By the identifiers of their songs.
    tracks: HashMap<String, Track>,
    /// The albums that came last.
    added: Vec<usize>,
}

impl Records {
    /// Reads all the songs of these directories.
    pub fn read(directories: &[PathBuf]) -> Self {
        let found = directories.iter().flat_map(|root| drive::find(root));
        let mut read: Vec<_> = found
            .filter_map(|found| Some((song(&found)?, found)))
            .collect();
        read.sort_by_key(|(_, found)| Reverse(found.written));
        let added = read.iter().map(|(song, _)| Clue::Song(song.id.clone()));
        let added: Vec<_> = added.collect();
        let tracks = read
            .into_iter()
            .map(|(song, found)| Track::new(song, Source::Drive(found)));
        Self::new(tracks.collect(), &added)
    }

    /// The clues lead to the albums that came last.
    pub fn new(mut tracks: Vec<Track>, added: &[Clue]) -> Self {
        // Two drives can hold the same songs.
        let mut known = HashSet::new();
        tracks.retain(|track| known.insert(track.song().id.clone()));
        let library = Library::new(tracks.iter().map(|track| track.song().clone()));
        let places = library
            .albums
            .iter()
            .enumerate()
            .flat_map(|(place, album)| {
                let songs = album.songs.iter();
                songs.map(move |song| (song.id.clone(), place))
            });
        Self {
            artists: library.artists(),
            places: places.collect(),
            added: library.row(added),
            tracks: tracks
                .into_iter()
                .map(|track| (track.song().id.clone(), track))
                .collect(),
            library,
        }
    }

    pub fn albums(&self) -> &[Album] {
        &self.library.albums
    }

    pub fn artists(&self) -> &[Artist] {
        &self.artists
    }

    pub fn added(&self) -> &[usize] {
        &self.added
    }

    /// The places of the albums of these songs, each once.
    pub fn row(&self, songs: &[String]) -> Vec<usize> {
        let mut row = Vec::new();
        for album in songs.iter().filter_map(|song| self.album_of(song)) {
            if !row.contains(&album) && row.len() < ALBUMS_PER_ROW {
                row.push(album);
            }
        }
        row
    }

    /// The place of the album of a song.
    pub fn album_of(&self, song: &str) -> Option<usize> {
        self.places.get(song).copied()
    }

    /// All the songs, album after album.
    pub fn all(&self) -> Vec<Track> {
        let songs = self.library.songs();
        songs.filter_map(|song| self.track(song)).cloned().collect()
    }

    pub fn tracks(&self) -> impl Iterator<Item = &Track> {
        self.tracks.values()
    }

    /// Those of an album, in its order.
    pub fn tracks_of(&self, album: &Album) -> Vec<Track> {
        let tracks = album.songs.iter().filter_map(|song| self.track(song));
        tracks.cloned().collect()
    }

    /// The one that has the cover of an album.
    pub fn face_of(&self, album: &Album) -> Option<&Track> {
        self.tracks.get(&album.id)
    }

    fn track(&self, song: &Song) -> Option<&Track> {
        self.tracks.get(&song.id)
    }
}

fn song(found: &Found) -> Option<Song> {
    found
        .read()
        .inspect_err(|error: &io::Error| warn!(%error, "a song is not read"))
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::track::test::track;

    #[test]
    fn what_was_written_last_comes_first() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let ago = |hours: u64| SystemTime::now() - Duration::from_secs(3600 * hours);
        for (album, hours) in [("Dawn", 3), ("Dusk", 1), ("Moon", 2)] {
            let album = directory.path().join("Ada").join(album);
            fs::create_dir_all(&album)?;
            let song = File::create(album.join("1 - Song.wav"))?;
            io::copy(&mut &silence()[..], &mut &song)?;
            song.set_modified(ago(hours))?;
        }
        let records = Records::read(&[directory.path().to_owned()]);
        let titles = records
            .added()
            .iter()
            .map(|&it| &records.albums()[it].title);
        let titles: Vec<_> = titles.flatten().collect();
        assert_eq!(titles, ["Dusk", "Moon", "Dawn"]);
        assert_eq!(records.all().len(), 3);
        Ok(())
    }

    #[test]
    fn a_song_of_two_drives_is_there_once() {
        let drive = || {
            ["a", "b"].map(|id| {
                track(Song {
                    id: id.to_owned(),
                    ..Song::default()
                })
            })
        };
        let records = Records::new([drive(), drive()].concat(), &[]);
        assert_eq!(records.all().len(), 2);
        assert_eq!(records.albums()[0].songs.len(), 2);
    }

    /// The smallest file of a song.
    fn silence() -> Vec<u8> {
        let mut file = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        file.extend([0x44, 0xac, 0, 0, 0x88, 0x58, 0x01, 0, 2, 0, 16, 0]);
        file.extend(b"data\x02\0\0\0\0\0");
        file
    }
}
