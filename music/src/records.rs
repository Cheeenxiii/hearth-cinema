//! All that the listener has, ready to be shown and played.

use hearth_kit::covers::AccountCovers;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::iter;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::downloads::Copies;
use crate::drive::{self, Found};
use crate::library::{ALBUMS_PER_ROW, Album, Artist, Clue, Library, Song};
use crate::names::Names;
use crate::server::{self, Row, Server};
use crate::track::{Source, Track};

/// What one place has: the drives, or the server.
#[derive(Default)]
pub struct Shelf {
    pub tracks: Vec<Track>,
    /// Those that were copied from the server, and that it does not give.
    pub kept: Vec<Track>,
    /// Lead to the albums that came last, and to those played last elsewhere.
    pub added: Vec<Clue>,
    pub played: Vec<Clue>,
    pub playlists: Vec<Listing>,
}

/// Songs that the listener put together, by their identifiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    /// As the server knows it; `None` with the title.
    pub id: Option<String>,
    /// `None` for those that they added to their list.
    pub title: Option<String>,
    pub songs: Vec<String>,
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
            tracks: read
                .into_iter()
                .map(|(song, found)| Track::new(song, Source::Drive(found)))
                .collect(),
            ..Self::default()
        }
    }

    pub fn of_server(
        server: &Arc<dyn Server>,
        copies: &Copies,
        covers: Option<&Arc<AccountCovers>>,
    ) -> server::Result<Self> {
        let songs = server.songs()?.into_iter();
        Ok(Self {
            added: unless_absent(server.row(Row::AddedLately))?,
            played: unless_absent(server.row(Row::PlayedLately))?,
            tracks: songs
                .map(|song| {
                    let covers = covers.cloned();
                    let source = Source::Server(Arc::clone(server), copies.clone(), covers);
                    Track::new(song, source)
                })
                .collect(),
            ..Self::default()
        })
    }
}

impl Listing {
    /// Those that have songs. It asks for one after the other, as long as
    /// `is_wanted`: a server can have many.
    pub fn all_of_server(
        server: &dyn Server,
        is_wanted: impl Fn() -> bool,
    ) -> server::Result<Vec<Self>> {
        let ids = |songs: Vec<Song>| songs.into_iter().map(|song| song.id).collect();
        let mut all = vec![Self {
            id: None,
            title: None,
            songs: ids(unless_absent(server.list())?),
        }];
        for playlist in unless_absent(server.playlists())? {
            if !is_wanted() {
                break;
            }
            all.push(Self {
                songs: ids(unless_absent(server.playlist(&playlist.id))?),
                id: Some(playlist.id),
                title: Some(playlist.title),
            });
        }
        all.retain(|listing| !listing.songs.is_empty());
        Ok(all)
    }

    /// Puts a song at the start of the list of the listener, or takes it out.
    pub fn put_in_list(playlists: &mut Vec<Self>, song: &str, is_in: bool) {
        let place = playlists.iter().position(|it| it.title.is_none());
        let mut songs = place.map_or_else(Vec::new, |place| playlists.remove(place).songs);
        put_in(&mut songs, song, is_in);
        if !songs.is_empty() {
            let list = Self {
                id: None,
                title: None,
                songs,
            };
            playlists.insert(0, list);
        }
    }
}

/// Puts a song at the start of a list, unless it is there, or takes it out.
pub fn put_in(list: &mut Vec<String>, song: &str, is_in: bool) {
    if !is_in {
        list.retain(|it| it != song);
    } else if !list.iter().any(|it| it == song) {
        list.insert(0, song.to_owned());
    }
}

/// Nothing in place of what the server fails to give, as the rest can do without it,
/// unless it gives nothing at all for now.
fn unless_absent<T>(given: server::Result<Vec<T>>) -> server::Result<Vec<T>> {
    match given {
        Err(server::Error::Http(error)) if error.is_absence() => Err(error.into()),
        Err(error) => {
            warn!(%error, "a part of what the server has is not read");
            Ok(Vec::new())
        }
        given => given,
    }
}

/// A [`Listing`], with what is here of it.
pub struct Playlist {
    id: Option<String>,
    pub title: Option<String>,
    /// One at least, in the order of the listener. The same can come twice.
    pub tracks: Vec<Track>,
    /// Those that have the covers of its first albums, four at most.
    pub faces: Vec<Track>,
}

#[derive(Default)]
pub struct Records {
    library: Library,
    artists: Vec<Artist>,
    names: Names,
    /// The place of the album of each song, by the identifier of the song.
    places: HashMap<String, usize>,
    /// By the identifiers of their songs.
    tracks: HashMap<String, Track>,
    /// The albums that came last.
    added: Vec<usize>,
    /// Those that were played last elsewhere.
    played: Vec<usize>,
    playlists: Vec<Playlist>,
    /// The songs that are played from a drive, by what the server calls them.
    twins: HashMap<String, String>,
}

/// As many as a square of them shows.
const FACES: usize = 4;

impl Records {
    /// What the drives and the server have, together. A song that both have is
    /// played from the drive. `list` has the songs of the drives that the listener put
    /// in their list.
    pub fn join(drives: &Shelf, server: &Shelf, list: &[String]) -> Self {
        let theirs = || server.tracks.iter().chain(&server.kept);
        let twins = twins(&drives.tracks, theirs());
        let alone = theirs().filter(|track| !twins.songs.contains_key(&track.song().id));
        let mut records = Self::new(drives.tracks.iter().chain(alone).cloned().collect(), &[]);
        let row = |clues: &[Clue]| {
            let clues = clues.iter().map(|clue| twins.of(clue));
            records.library.row(&clues.collect::<Vec<_>>())
        };
        records.added = in_turn(&row(&drives.added), &row(&server.added));
        records.played = in_turn(&row(&drives.played), &row(&server.played));
        let here = |song| {
            let song = twins.songs.get(song).unwrap_or(song);
            records.tracks.get(song).cloned()
        };
        let playlist = |id: Option<&String>, title: Option<&String>, tracks: Vec<_>| Playlist {
            id: id.cloned(),
            title: title.cloned(),
            faces: records.faces_of(&tracks),
            tracks,
        };
        let (listed, others): (Vec<_>, Vec<_>) =
            server.playlists.iter().partition(|it| it.title.is_none());
        let mut listed: Vec<_> = list
            .iter()
            .chain(listed.iter().flat_map(|it| &it.songs))
            .filter_map(here)
            .collect();
        let mut known = HashSet::new();
        listed.retain(|track| known.insert(track.song().id.clone()));
        let others = others.into_iter().map(|listing| {
            let tracks = listing.songs.iter().filter_map(here);
            playlist(
                listing.id.as_ref(),
                listing.title.as_ref(),
                tracks.collect(),
            )
        });
        let playlists = iter::once(playlist(None, None, listed)).chain(others);
        records.playlists = playlists.filter(|it| !it.tracks.is_empty()).collect();
        for (song, twin) in &twins.songs {
            if let Some(&place) = records.places.get(twin) {
                records.places.insert(song.clone(), place);
            }
        }
        records.twins = twins.songs;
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
        let artists = library.artists();
        Self {
            names: Names::of(&library, &artists),
            artists,
            places: places.collect(),
            added: library.row(added),
            played: Vec::new(),
            playlists: Vec::new(),
            twins: HashMap::new(),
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

    pub fn playlists(&self) -> &[Playlist] {
        &self.playlists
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

    /// The places of the albums of these songs, each once.
    pub fn albums_of(&self, songs: &[String]) -> Vec<usize> {
        each_once(songs.iter().filter_map(|song| self.album_of(song)))
    }

    /// The place of the album of a song.
    pub fn album_of(&self, song: &str) -> Option<usize> {
        self.places.get(song).copied()
    }

    pub fn names(&self) -> &Names {
        &self.names
    }

    /// What the same song is called here: a drive that has it too may have come, or
    /// left.
    pub fn song_as_in<'a>(&'a self, before: &'a Self, song: &'a str) -> Option<&'a str> {
        let is_here = |song: &&str| self.tracks.contains_key(*song);
        let on_drive = self.twins.get(song).map(String::as_str);
        let on_server = || {
            let mut twins = before.twins.iter();
            let (server, _) = twins.find(|(_, twin)| *twin == song)?;
            Some(server.as_str())
        };
        Some(song)
            .filter(is_here)
            .or(on_drive)
            .or_else(|| on_server().filter(is_here))
    }

    /// The place of what was at another one before the songs were read again. An
    /// album is known by any of its songs: the others may be gone.
    pub fn album_as_in(&self, before: &Self, place: usize) -> Option<usize> {
        let mut songs = before.albums().get(place)?.songs.iter();
        songs.find_map(|song| self.album_of(self.song_as_in(before, &song.id)?))
    }

    pub fn artist_as_in(&self, before: &Self, place: usize) -> Option<usize> {
        let name = &before.artists.get(place)?.name;
        self.artists.iter().position(|it| it.name == *name)
    }

    pub fn playlist_as_in(&self, before: &Self, place: usize) -> Option<usize> {
        let id = &before.playlists.get(place)?.id;
        self.playlists.iter().position(|it| it.id == *id)
    }

    /// All the songs, album after album.
    pub fn all(&self) -> Vec<Track> {
        let songs = self.library.songs();
        songs.filter_map(|song| self.track(song)).cloned().collect()
    }

    pub fn tracks(&self) -> impl Iterator<Item = &Track> {
        self.tracks.values()
    }

    /// The song that has this identifier.
    pub fn find(&self, song: &str) -> Option<&Track> {
        self.tracks.get(song)
    }

    /// Those of an album, in its order.
    pub fn tracks_of(&self, album: &Album) -> Vec<Track> {
        let tracks = album.songs.iter().filter_map(|song| self.track(song));
        tracks.cloned().collect()
    }

    /// What the server calls a song that it has: it can have it twice, on two copies of
    /// an album.
    pub fn on_server(&self, track: &Track) -> Vec<String> {
        let id = &track.song().id;
        if track.server().is_some() {
            return vec![id.clone()];
        }
        let twins = self.twins.iter().filter(|(_, twin)| *twin == id);
        let mut songs: Vec<_> = twins.map(|(song, _)| song.clone()).collect();
        songs.sort_unstable();
        songs
    }

    /// Whether the listener put this song in their list.
    pub fn is_in_list(&self, track: &Track) -> bool {
        let mut lists = self.playlists.iter();
        let list = lists.find(|playlist| playlist.title.is_none());
        let mut tracks = list.iter().flat_map(|list| &list.tracks);
        tracks.any(|it| it.song().id == track.song().id)
    }

    /// The one whose page has this album.
    pub fn artist_of(&self, album: usize) -> Option<usize> {
        let mut artists = self.artists.iter();
        artists.position(|artist| artist.albums.contains(&album))
    }

    /// The one that has the cover of an album.
    pub fn face_of(&self, album: &Album) -> Option<&Track> {
        self.tracks.get(&album.id)
    }

    /// The one that has the cover of the album of a song.
    pub fn face_of_song(&self, song: &Song) -> Option<&Track> {
        self.face_of(self.albums().get(self.album_of(&song.id)?)?)
    }

    fn faces_of(&self, tracks: &[Track]) -> Vec<Track> {
        let mut known = HashSet::new();
        let albums = tracks.iter().filter_map(|it| self.album_of(&it.song().id));
        let albums = albums.filter(|&album| known.insert(album)).take(FACES);
        let faces = albums.filter_map(|album| self.face_of(self.albums().get(album)?));
        faces.cloned().collect()
    }

    fn track(&self, song: &Song) -> Option<&Track> {
        self.find(&song.id)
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

fn twins<'a>(drives: &[Track], server: impl Iterator<Item = &'a Track>) -> Twins {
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
    for song in server.map(Track::song) {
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

    use hearth_kit::http;

    use super::*;
    use crate::server::test::{Noting, song};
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
        let records = Records::join(&shelf, &Shelf::default(), &[]);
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
            ..Shelf::default()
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
        let records = Records::join(&drives, &server, &[]);
        assert_eq!(
            songs(&records),
            [["drive Dawn 1", "drive Dawn 2", "server Dawn 3"]]
        );
        assert_eq!(records.played(&[]), [0]);
        assert_eq!(records.album_of("server Dawn 1"), Some(0));
    }

    /// Known by its title.
    fn listing(title: Option<&str>, songs: &[&str]) -> Listing {
        Listing {
            id: title.map(str::to_owned),
            title: title.map(str::to_owned),
            songs: songs.iter().map(|song| (*song).to_owned()).collect(),
        }
    }

    #[test]
    fn a_playlist_has_the_songs_that_are_here_in_its_order() {
        let drives = shelf("drive", "Dawn", &["Low"]);
        let mut server = shelf("server", "Dawn", &["Low", "High"]);
        let (low, high) = ("server Dawn 1", "server Dawn 2");
        server.playlists = vec![
            listing(None, &["gone"]),
            listing(Some("Night"), &[high, "gone", low, high]),
        ];
        let records = Records::join(&drives, &server, &[]);
        let [night] = records.playlists() else {
            panic!("only one has songs");
        };
        assert_eq!(night.title.as_deref(), Some("Night"));
        let songs: Vec<_> = night.tracks.iter().map(|it| &*it.song().id).collect();
        assert_eq!(songs, [high, "drive Dawn 1", high]);
        assert_eq!(night.faces.len(), 1);
    }

    #[test]
    fn a_playlist_that_fails_does_not_hide_the_others() {
        let titles = |failure| {
            let playlists = [("Dawn", None), ("Night", Some(failure)), ("Tide", None)];
            let server = Noting::with_playlists(playlists);
            let read = Listing::all_of_server(&server, || true).ok()?.into_iter();
            Some(read.filter_map(|it| it.title).collect::<Vec<_>>())
        };
        let others = Some(vec!["Dawn".to_owned(), "Tide".to_owned()]);
        assert_eq!(titles(|| http::Error::Missing), others);
        // They are asked for again.
        assert_eq!(titles(|| http::Error::Starting), None);
    }

    #[test]
    fn a_song_is_the_same_when_a_drive_brings_it_or_takes_it_away() {
        let drives = shelf("drive", "Dawn", &["Low"]);
        let server = shelf("server", "Dawn", &["Low", "High"]);
        let without = Records::join(&Shelf::default(), &server, &[]);
        let with = Records::join(&drives, &server, &[]);
        let (on_drive, on_server) = ("drive Dawn 1", "server Dawn 1");
        assert_eq!(with.song_as_in(&without, on_server), Some(on_drive));
        assert_eq!(without.song_as_in(&with, on_drive), Some(on_server));
        assert_eq!(with.song_as_in(&with, on_drive), Some(on_drive));
        assert_eq!(without.song_as_in(&with, "gone"), None);
        assert_eq!(without.album_as_in(&with, 0), Some(0));
    }

    #[test]
    fn a_playlist_is_not_taken_for_another_with_its_title() {
        let read = |playlists: &[(&str, &str)]| {
            let mut server = shelf("server", "Dawn", &["Low"]);
            let night = playlists.iter().map(|(id, song)| Listing {
                id: Some((*id).to_owned()),
                ..listing(Some("Night"), &[song])
            });
            let list = listing(None, &["server Dawn 1"]);
            server.playlists = iter::once(list).chain(night).collect();
            Records::join(&Shelf::default(), &server, &[])
        };
        let here = "server Dawn 1";
        let before = read(&[("1", here), ("2", here), ("3", here)]);
        // Nothing of the first was copied.
        let after = read(&[("1", "gone"), ("3", here), ("2", here)]);
        let places = [0, 1, 2, 3, 4].map(|place| after.playlist_as_in(&before, place));
        assert_eq!(places, [Some(0), None, Some(2), Some(1), None]);
    }

    #[test]
    fn another_album_with_the_same_title_is_not_hidden() {
        let drives = shelf("drive", "Ada", &["Blue", "Navy", "Sky"]);
        let server = shelf("server", "Ada", &["Green", "Lime"]);
        let records = Records::join(&drives, &server, &[]);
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
        let records = Records::join(&both("drive"), &both("server"), &[]);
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
        let records = Records::join(&drives, &server, &[]);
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
        let records = Records::join(&drives, &server, &[]);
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
        let records = Records::join(&drives, &server, &[]);
        assert_eq!(records.added(), [2, 3, 0, 1]);
    }

    /// The smallest file of a song.
    fn silence() -> Vec<u8> {
        let mut file = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        file.extend([0x44, 0xac, 0, 0, 0x88, 0x58, 0x01, 0, 2, 0, 16, 0]);
        file.extend(b"data\x02\0\0\0\0\0");
        file
    }

    #[test]
    fn a_song_of_a_drive_is_put_in_the_list_of_the_server() {
        let drives = shelf("drive", "Dawn", &["Low"]);
        let mut server = shelf("server", "Dawn", &["Low", "High"]);
        let join = |server: &Shelf| Records::join(&drives, server, &[]);
        let records = join(&server);
        let tracks = records.tracks_of(&records.albums()[0]);
        assert_eq!(records.on_server(&tracks[0]), ["server Dawn 1"]);
        let only_there = song(&Arc::default(), "High");
        assert_eq!(records.on_server(&only_there), ["High"]);
        assert!(!records.is_in_list(&tracks[0]));
        for song in ["server Dawn 1", "server Dawn 2", "server Dawn 1"] {
            Listing::put_in_list(&mut server.playlists, song, true);
        }
        let records = join(&server);
        assert!(tracks.iter().all(|track| records.is_in_list(track)));
        assert_eq!(records.playlists()[0].tracks.len(), 2);
        for song in ["server Dawn 1", "server Dawn 2"] {
            Listing::put_in_list(&mut server.playlists, song, false);
        }
        assert!(join(&server).playlists().is_empty());
        let alone = Records::join(&drives, &Shelf::default(), &[]);
        assert!(alone.on_server(&tracks[0]).is_empty());
        // It is then kept here.
        let list = ["gone", "drive Dawn 1"].map(str::to_owned);
        let alone = Records::join(&drives, &Shelf::default(), &list);
        assert!(alone.is_in_list(&tracks[0]));
        assert_eq!(alone.playlists()[0].tracks.len(), 1);
        Listing::put_in_list(&mut server.playlists, "server Dawn 1", true);
        let both = Records::join(&drives, &server, &list);
        assert_eq!(both.playlists()[0].tracks.len(), 1);
        // The server has two copies of the album.
        let mut copies = shelf("copy", "Dawn", &["Low"]);
        copies
            .tracks
            .extend(shelf("server", "Dawn", &["Low"]).tracks);
        let twice = join(&copies).on_server(&tracks[0]);
        assert_eq!(twice, ["copy Dawn 1", "server Dawn 1"]);
    }
}
