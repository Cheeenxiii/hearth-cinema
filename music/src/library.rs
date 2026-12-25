//! The songs that the listener has, by album and by artist.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub disc: Option<u32>,
    pub track: Option<u32>,
    pub year: Option<u32>,
    pub length: Duration,
    /// What the server calls its cover. That of a song of a drive is looked for
    /// beside it.
    pub cover: Option<String>,
    /// Where the song is kept, without the directory of its disc: songs of one
    /// album stay together there, even when nothing tells who made it.
    pub shelf: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    /// That of its first song, which has its cover.
    pub id: String,
    /// `None` for songs outside any album.
    pub title: Option<String>,
    /// `None` when it has several, or none is known.
    pub artist: Option<String>,
    pub year: Option<u32>,
    /// In the order of the album, disc after disc.
    pub songs: Vec<Song>,
}

impl Album {
    pub fn length(&self) -> Duration {
        self.songs.iter().map(|song| song.length).sum()
    }
}

/// Sorted by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    pub albums: Vec<Album>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Artist<'a> {
    pub name: &'a str,
    /// The latest first.
    pub albums: Vec<&'a Album>,
}

impl Library {
    pub fn new(songs: impl IntoIterator<Item = Song>) -> Self {
        let mut albums = BTreeMap::<_, Vec<Song>>::new();
        for song in songs {
            let title = song.album.as_deref().map(str::to_lowercase);
            let maker = match &song.album_artist {
                Some(artist) => (Some(artist.to_lowercase()), None),
                None => (None, Some(song.shelf.clone())),
            };
            albums.entry((title, maker)).or_default().push(song);
        }
        let mut albums: Vec<_> = albums
            .into_values()
            .flat_map(split_namesakes)
            .filter_map(album)
            .collect();
        // Songs outside any album come last.
        albums.sort_by_cached_key(|album| {
            let name = album.title.as_deref().map(sort_key);
            (name.is_none(), name, album.artist.as_deref().map(sort_key))
        });
        Self { albums }
    }

    /// Those who made an album, sorted by name.
    pub fn artists(&self) -> Vec<Artist<'_>> {
        let mut artists = BTreeMap::<_, Artist<'_>>::new();
        for album in &self.albums {
            let Some(name) = album.artist.as_deref() else {
                continue;
            };
            let artist = artists.entry(sort_key(name)).or_insert(Artist {
                name,
                albums: Vec::new(),
            });
            artist.albums.push(album);
        }
        let mut artists: Vec<_> = artists.into_values().collect();
        for artist in &mut artists {
            artist
                .albums
                .sort_by_key(|album| std::cmp::Reverse(album.year));
        }
        artists
    }

    /// The album with this title on this [shelf](Song::shelf).
    pub fn album(&self, shelf: &str, title: Option<&str>) -> Option<&Album> {
        let lower = |title: Option<&str>| title.map(str::to_lowercase);
        let title = lower(title);
        self.albums.iter().find(|album| {
            lower(album.title.as_deref()) == title
                && album.songs.iter().any(|song| song.shelf == shelf)
        })
    }

    pub fn songs(&self) -> impl Iterator<Item = &Song> {
        self.albums.iter().flat_map(|album| &album.songs)
    }
}

/// Two albums of one artist can have the same title: then the same place in the
/// album is taken twice, on two shelves.
fn split_namesakes(songs: Vec<Song>) -> Vec<Vec<Song>> {
    let mut places = HashMap::new();
    let is_one_album = songs
        .iter()
        .filter(|song| song.track.is_some())
        .all(|song| *places.entry(place(song)).or_insert(&song.shelf) == &song.shelf);
    if is_one_album {
        return vec![songs];
    }
    let mut albums = BTreeMap::<_, Vec<_>>::new();
    for song in songs {
        albums.entry(song.shelf.clone()).or_default().push(song);
    }
    albums.into_values().collect()
}

/// The disc and the number. A song without a number comes after those that have
/// one.
fn place(song: &Song) -> (u32, u32) {
    (song.disc.unwrap_or(1), song.track.unwrap_or(u32::MAX))
}

fn album(mut songs: Vec<Song>) -> Option<Album> {
    songs.sort_by(|one, other| {
        place(one)
            .cmp(&place(other))
            .then_with(|| sort_key(&one.title).cmp(&sort_key(&other.title)))
    });
    let first = songs.first()?;
    let maker = |song: &Song| song.album_artist.clone().or_else(|| song.artist.clone());
    let artist = maker(first);
    let lower = |artist: Option<String>| artist.map(|it| it.to_lowercase());
    let is_shared = songs
        .iter()
        .all(|song| lower(maker(song)) == lower(artist.clone()));
    Some(Album {
        id: first.id.clone(),
        title: first.album.clone(),
        artist: artist.filter(|_| is_shared),
        year: songs.iter().filter_map(|song| song.year).max(),
        songs,
    })
}

/// What names are sorted by: without case, nor the article before the name of a
/// band.
fn sort_key(name: &str) -> String {
    let name = name.to_lowercase();
    match name.strip_prefix("the ") {
        Some(bare) => bare.to_owned(),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, artist: &str, album: &str, track: u32) -> Song {
        Song {
            id: title.into(),
            title: title.into(),
            artist: Some(artist.into()),
            album: Some(album.into()),
            track: Some(track),
            shelf: album.into(),
            ..Song::default()
        }
    }

    fn titles(album: &Album) -> Vec<&str> {
        album.songs.iter().map(|song| &*song.title).collect()
    }

    #[test]
    fn an_album_goes_disc_after_disc() {
        let on_disc = |disc, song| Song {
            disc: Some(disc),
            ..song
        };
        let library = Library::new([
            on_disc(2, song("C", "Ada", "Tides", 1)),
            on_disc(1, song("B", "Ada", "Tides", 2)),
            song("A", "Ada", "tides", 1),
        ]);
        // The third has the same title, on another shelf.
        assert_eq!(library.albums.len(), 2);
        let library = Library::new(library.songs().cloned().map(|song| Song {
            shelf: "one".into(),
            ..song
        }));
        assert_eq!(library.albums.len(), 1);
        assert_eq!(titles(&library.albums[0]), ["A", "B", "C"]);
    }

    #[test]
    fn a_compilation_is_one_album_without_an_artist() {
        let library = Library::new([song("A", "Ada", "Hits", 1), song("B", "Bo", "Hits", 2)]);
        assert_eq!(library.albums.len(), 1);
        assert_eq!(library.albums[0].artist, None);
        assert_eq!(library.artists(), []);
    }

    #[test]
    fn two_albums_with_the_same_title_stay_apart() {
        let by = |artist: &str, song| Song {
            album_artist: Some(artist.into()),
            shelf: String::new(),
            ..song
        };
        let library = Library::new([
            by("Bo", song("B", "Bo", "Greatest Hits", 1)),
            by("Ada", song("A", "Ada and Bo", "Greatest Hits", 1)),
        ]);
        let artists: Vec<_> = library.artists().iter().map(|it| it.name).collect();
        assert_eq!(artists, ["Ada", "Bo"]);
    }

    #[test]
    fn two_albums_of_an_artist_with_the_same_title_stay_apart() {
        let of = |shelf: &str, song| Song {
            album_artist: Some("Ada".into()),
            shelf: shelf.into(),
            ..song
        };
        // Only one says that it has a single disc.
        let blue = [1, 2].map(|track| Song {
            disc: Some(1),
            ..of("blue", song("Blue", "Ada", "Ada", track))
        });
        let green = [1, 2].map(|track| of("green", song("Green", "Ada", "Ada", track)));
        let library = Library::new(blue.into_iter().chain(green));
        let albums: Vec<_> = library.albums.iter().map(titles).collect();
        assert_eq!(albums, [["Blue"; 2], ["Green"; 2]]);
    }

    #[test]
    fn albums_on_one_shelf_are_found_by_their_title() {
        let on_shelf = |song| Song {
            shelf: "all".into(),
            ..song
        };
        let library = Library::new([
            on_shelf(song("A", "Ada", "Tides", 1)),
            on_shelf(song("B", "Ada", "Moon", 1)),
        ]);
        assert_eq!(
            library.album("all", Some("moon")).map(titles),
            Some(vec!["B"])
        );
        assert_eq!(library.album("all", Some("Sun")), None);
        assert_eq!(library.album("other", Some("Moon")), None);
    }

    #[test]
    fn an_artist_written_in_two_ways_is_one() {
        let by = |artist: &str, song| Song {
            album_artist: Some(artist.into()),
            ..song
        };
        let library = Library::new([
            by("Ada", song("A", "Ada", "Tides", 1)),
            by("ADA", song("B", "Ada", "Tides", 2)),
        ]);
        assert_eq!(library.artists().len(), 1);
        assert_eq!(library.albums[0].artist.as_deref(), Some("Ada"));
    }

    #[test]
    fn names_are_sorted_without_their_article_and_loose_songs_come_last() {
        let loose = Song {
            album: None,
            ..song("Loose", "Ada", "", 1)
        };
        let library = Library::new([
            loose,
            song("A", "The Zebras", "The Moon", 1),
            song("B", "The Zebras", "Night", 1),
            song("C", "Ada", "Dawn", 1),
        ]);
        let albums = library.albums.iter().map(|it| it.title.as_deref());
        let expected = [Some("Dawn"), Some("The Moon"), Some("Night"), None];
        assert_eq!(albums.collect::<Vec<_>>(), expected);
    }

    #[test]
    fn the_latest_album_of_an_artist_comes_first() {
        let of = |year, song| Song {
            year: Some(year),
            ..song
        };
        let library = Library::new([
            of(1999, song("A", "Ada", "Dawn", 1)),
            of(2005, song("B", "Ada", "Dusk", 1)),
        ]);
        let years: Vec<_> = library.artists()[0]
            .albums
            .iter()
            .map(|it| it.year)
            .collect();
        assert_eq!(years, [Some(2005), Some(1999)]);
    }
}
