//! All that the listener has, ready to be shown and played.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use hearth_kit::http;
use tracing::warn;

use crate::drive::{self, Found};
use crate::library::{ALBUMS_PER_ROW, Album, Artist, Clue, Library, Song};
use crate::server::{self, Row, Server};
use crate::track::{Source, Track};

/// What one place has: the drives, or the server.
#[derive(Default)]
pub struct Shelf {
    pub tracks: Vec<Track>,
    /// Lead to the albums that came last, and to those played last elsewhere.
    pub added: Vec<Clue>,
    pub played: Vec<Clue>,
}

impl Shelf {
    /// Reads all the songs of these directories.
    pub fn of_directories(directories: &[PathBuf]) -> Self {
        let found = directories.iter().flat_map(|root| drive::find(root));
        let mut read: Vec<_> = found
            .filter_map(|found| Some((song(&found)?, found)))
            .collect();
        read.sort_by_key(|(_, found)| Reverse(found.written));
        let added = read.iter().map(|(song, _)| Clue::Song(song.id.clone()));
        Self {
            added: added.collect(),
            played: Vec::new(),
            tracks: read
                .into_iter()
                .map(|(song, found)| Track::new(song, Source::Drive(found)))
                .collect(),
        }
    }

    pub fn of_server(server: &Arc<dyn Server>) -> server::Result<Self> {
        let songs = server.songs()?.into_iter();
        let row = |row| match server.row(row) {
            Err(error @ server::Error::Http(http::Error::Unreachable(_))) => Err(error),
            // The songs can be played without it.
            Err(error) => {
                warn!(%error, "a row of the server is not read");
                Ok(Vec::new())
            }
            row => row,
        };
        Ok(Self {
            added: row(Row::AddedLately)?,
            played: row(Row::PlayedLately)?,
            tracks: songs
                .map(|song| Track::new(song, Source::Server(Arc::clone(server))))
                .collect(),
        })
    }
}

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
    /// Those that were played last elsewhere.
    played: Vec<usize>,
}

impl Records {
    /// What the drives and the server have, together. A song that both have is
    /// played from the drive.
    pub fn join(drives: &Shelf, server: &Shelf) -> Self {
        let twins = twins(&drives.tracks, &server.tracks);
        let alone = server.tracks.iter();
        let alone = alone.filter(|track| !twins.songs.contains_key(&track.song().id));
        let mut records = Self::new(drives.tracks.iter().chain(alone).cloned().collect(), &[]);
        let row = |clues: &[Clue]| {
            let clues = clues.iter().map(|clue| twins.of(clue));
            records.library.row(&clues.collect::<Vec<_>>())
        };
        records.added = in_turn(&row(&drives.added), &row(&server.added));
        records.played = in_turn(&row(&drives.played), &row(&server.played));
        for (song, twin) in twins.songs {
            if let Some(&place) = records.places.get(&twin) {
                records.places.insert(song, place);
            }
        }
        records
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
            played: Vec::new(),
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

    /// The places of the albums of these songs, then those of the albums that were
    /// played elsewhere, each once.
    pub fn played(&self, songs: &[String]) -> Vec<usize> {
        let here = songs.iter().filter_map(|song| self.album_of(song));
        each_once(here.chain(self.played.iter().copied()))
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

fn each_once(albums: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut known = HashSet::new();
    albums
        .filter(|&album| known.insert(album))
        .take(ALBUMS_PER_ROW)
        .collect()
}

/// One of each in turn, as long as both have some.
fn in_turn(one: &[usize], other: &[usize]) -> Vec<usize> {
    let longest = one.len().max(other.len());
    each_once((0..longest).flat_map(|place| {
        [one.get(place), other.get(place)]
            .into_iter()
            .flatten()
            .copied()
    }))
}

/// The songs of the server that a drive has too.
#[derive(Default)]
struct Twins {
    /// The identifier of the one of the drive, by that of the one of the server.
    songs: HashMap<String, String>,
    /// The same, by the shelf of the server.
    shelves: HashMap<String, String>,
}

impl Twins {
    fn of(&self, clue: &Clue) -> Clue {
        let twin = match clue {
            Clue::Song(song) => self.songs.get(song),
            Clue::Shelf(shelf) => self.shelves.get(shelf),
        };
        twin.map_or_else(|| clue.clone(), |song| Clue::Song(song.clone()))
    }
}

fn twins(drives: &[Track], server: &[Track]) -> Twins {
    let library = Library::new(drives.iter().map(|track| track.song().clone()));
    let mut on_drives = HashMap::<_, Vec<_>>::new();
    for (album, songs) in library.albums.iter().map(|album| &album.songs).enumerate() {
        for song in songs {
            if let Some(place) = place_of(song) {
                on_drives.entry(place).or_default().push((album, song));
            }
        }
    }
    let mut albums = HashMap::<_, Vec<_>>::new();
    for song in server.iter().map(Track::song) {
        // The server does not always give an album a shelf.
        let title = song.album.as_deref().map(str::to_lowercase);
        let artist = song.album_artist.as_deref().map(str::to_lowercase);
        let album = (&song.shelf, title, artist);
        albums.entry(album).or_default().push(song);
    }
    let mut twins = Twins::default();
    for ((shelf, ..), songs) in albums {
        let pairs = pairs(&songs, &on_drives);
        // Without the name of its artist, what is left would be another album.
        let is_joined = pairs.len() == songs.len()
            || pairs
                .iter()
                .all(|(song, twin)| song.album_artist.is_some() && twin.album_artist.is_some());
        if let Some((_, first)) = pairs.first()
            && is_joined
        {
            if !shelf.is_empty() {
                twins.shelves.insert(shelf.clone(), first.id.clone());
            }
            let pairs = pairs.iter();
            let pairs = pairs.map(|(song, twin)| (song.id.clone(), twin.id.clone()));
            twins.songs.extend(pairs);
        }
    }
    twins
}

/// Each of these songs of an album with the one that has the same place in the same
/// album of the drives. None when the drives only have another album with the same
/// title.
fn pairs<'a>(
    songs: &[&'a Song],
    on_drives: &HashMap<Place, Vec<(usize, &'a Song)>>,
) -> Vec<(&'a Song, &'a Song)> {
    let mut albums = BTreeMap::<_, Vec<_>>::new();
    for &song in songs {
        let place = place_of(song);
        for &(album, twin) in place.iter().filter_map(|it| on_drives.get(it)).flatten() {
            albums.entry(album).or_default().push((song, twin));
        }
    }
    let same = |pairs: &[(&Song, &Song)]| {
        let same = pairs
            .iter()
            .filter(|(song, twin)| song.title.to_lowercase() == twin.title.to_lowercase());
        same.count()
    };
    let nearest = albums.into_values().max_by_key(|pairs| same(pairs));
    // Titles are not always written the same.
    nearest
        .filter(|pairs| 2 * same(pairs) >= pairs.len())
        .unwrap_or_default()
}

/// Its artist, its album, its disc and its number there.
type Place = (String, String, u32, u32);

fn place_of(song: &Song) -> Option<Place> {
    let artist = song.album_artist.as_ref().or(song.artist.as_ref())?;
    let album = song.album.as_ref()?;
    let disc = song.disc.unwrap_or(1);
    Some((
        artist.to_lowercase(),
        album.to_lowercase(),
        disc,
        song.track?,
    ))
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
        let shelf = Shelf::of_directories(&[directory.path().to_owned()]);
        let records = Records::join(&shelf, &Shelf::default());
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

    /// An album of Ada, of which the clue leads to the first song.
    fn shelf(source: &str, album: &str, titles: &[&str]) -> Shelf {
        let tracks = titles.iter().zip(1..).map(|(title, number)| {
            track(Song {
                id: format!("{source} {album} {number}"),
                title: (*title).to_owned(),
                album: Some(album.to_owned()),
                album_artist: Some("Ada".to_owned()),
                track: Some(number),
                shelf: format!("{source} {album}"),
                ..Song::default()
            })
        });
        Shelf {
            tracks: tracks.collect(),
            added: vec![Clue::Song(format!("{source} {album} 1"))],
            played: Vec::new(),
        }
    }

    fn songs(records: &Records) -> Vec<Vec<&str>> {
        let albums = records.albums().iter();
        let songs = albums.map(|album| album.songs.iter().map(|song| &*song.id).collect());
        songs.collect()
    }

    #[test]
    fn a_song_that_a_drive_has_too_is_played_from_there() {
        let drives = shelf("drive", "Dawn", &["Low", "High"]);
        let mut server = shelf("server", "Dawn", &["Low", "High (live)", "Slack"]);
        server.played = vec![Clue::Shelf("server Dawn".to_owned())];
        let records = Records::join(&drives, &server);
        assert_eq!(
            songs(&records),
            [["drive Dawn 1", "drive Dawn 2", "server Dawn 3"]]
        );
        assert_eq!(records.played(&[]), [0]);
        assert_eq!(records.album_of("server Dawn 1"), Some(0));
    }

    #[test]
    fn another_album_with_the_same_title_is_not_hidden() {
        let drives = shelf("drive", "Ada", &["Blue", "Navy", "Sky"]);
        let server = shelf("server", "Ada", &["Green", "Lime"]);
        let records = Records::join(&drives, &server);
        let counts: Vec<_> = songs(&records).iter().map(Vec::len).collect();
        assert_eq!(counts, [3, 2]);
    }

    #[test]
    fn two_albums_with_the_same_title_each_have_their_twin() {
        let both = |source: &str| {
            let mut blue = shelf(source, "Ada", &["Navy", "Sky"]);
            for (navy, title) in blue.tracks.clone().iter().zip(["Lime", "Moss"]) {
                let song = navy.song().clone();
                blue.tracks.push(track(Song {
                    id: format!("{source} {title}"),
                    title: title.to_owned(),
                    shelf: format!("{source} green"),
                    ..song
                }));
            }
            blue
        };
        let records = Records::join(&both("drive"), &both("server"));
        let songs = records.all();
        assert_eq!(songs.len(), 4);
        assert!(songs.iter().all(|it| it.song().id.starts_with("drive")));
    }

    #[test]
    fn an_album_in_two_directories_has_one_twin() {
        let mut drives = shelf("drive", "Tides", &["Low", "High"]);
        let last = drives.tracks.pop();
        drives.tracks.extend(last.map(|last| {
            track(Song {
                shelf: "elsewhere".to_owned(),
                ..last.song().clone()
            })
        }));
        let server = shelf("server", "Tides", &["Low", "High"]);
        let records = Records::join(&drives, &server);
        assert_eq!(songs(&records), [["drive Tides 1", "drive Tides 2"]]);
    }

    #[test]
    fn albums_that_the_server_does_not_name_are_not_taken_for_one() {
        let loose = |shelf: Shelf| {
            let tracks = shelf.tracks.iter().map(|it| {
                track(Song {
                    shelf: String::new(),
                    ..it.song().clone()
                })
            });
            tracks.collect::<Vec<_>>()
        };
        let mut drives = shelf("drive", "Dawn", &["Low", "High", "Slack"]);
        drives
            .tracks
            .extend(shelf("drive", "Dusk", &["Ebb"]).tracks);
        let mut server = Shelf::default();
        server
            .tracks
            .extend(loose(shelf("server", "Dawn", &["Low", "High", "Slack"])));
        server
            .tracks
            .extend(loose(shelf("server", "Dusk", &["Flow"])));
        let records = Records::join(&drives, &server);
        assert!(records.all().iter().any(|it| it.song().title == "Flow"));
        assert_eq!(records.all().len(), 5);
    }

    #[test]
    fn what_came_last_on_the_drives_and_on_the_server_takes_turns() {
        let join = |shelves: [Shelf; 2]| {
            let [mut one, other] = shelves;
            one.tracks.extend(other.tracks);
            one.added.extend(other.added);
            one
        };
        let drives = join(["C", "A"].map(|album| shelf("drive", album, &["Low"])));
        let server = join(["D", "B"].map(|album| shelf("server", album, &["Low"])));
        let records = Records::join(&drives, &server);
        assert_eq!(records.added(), [2, 3, 0, 1]);
    }

    /// The smallest file of a song.
    fn silence() -> Vec<u8> {
        let mut file = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        file.extend([0x44, 0xac, 0, 0, 0x88, 0x58, 0x01, 0, 2, 0, 16, 0]);
        file.extend(b"data\x02\0\0\0\0\0");
        file
    }
}
