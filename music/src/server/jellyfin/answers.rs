//! The answers of the server, as it writes them.

use std::time::Duration;

use jiff::Timestamp;
use serde::Deserialize;

use super::super::{lenient, whole};
use crate::library::Song;
use crate::lyrics::Lyrics;

const TICKS_PER_MILLISECOND: u64 = 10_000;

pub fn ticks(time: Duration) -> u64 {
    let milliseconds = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
    milliseconds.saturating_mul(TICKS_PER_MILLISECOND)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Items {
    #[serde(default, deserialize_with = "whole")]
    pub items: Vec<Item>,
}

/// A song, an album or a playlist.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    #[serde(default, deserialize_with = "lenient")]
    pub media_type: String,
    #[serde(default, deserialize_with = "lenient")]
    artists: Vec<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub album: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub album_id: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    album_artist: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    genres: Vec<String>,
    /// The disc.
    #[serde(default, deserialize_with = "lenient")]
    parent_index_number: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    index_number: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    production_year: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    run_time_ticks: u64,
    #[serde(default, deserialize_with = "lenient")]
    image_tags: Images,
    #[serde(default, deserialize_with = "lenient")]
    album_primary_image_tag: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Images {
    primary: Option<String>,
}

impl From<Items> for Vec<Song> {
    fn from(songs: Items) -> Self {
        songs.items.into_iter().map(Song::from).collect()
    }
}

impl From<Item> for Song {
    fn from(song: Item) -> Self {
        let number = |number: Option<u32>| number.filter(|&it| it > 0);
        // The songs of several albums can be in one directory, which has a single
        // cover.
        let own = song.image_tags.primary.map(|tag| (&song.id, tag));
        let cover = own.or(song.album_id.as_ref().zip(song.album_primary_image_tag));
        Self {
            cover: cover.map(|(item, tag)| format!("{item}/{tag}")),
            title: song.name,
            artist: (!song.artists.is_empty()).then(|| song.artists.join(", ")),
            album: song.album,
            album_artist: song.album_artist,
            genre: song.genres.into_iter().next(),
            disc: number(song.parent_index_number),
            track: number(song.index_number),
            year: number(song.production_year),
            length: Duration::from_millis(song.run_time_ticks / TICKS_PER_MILLISECOND),
            shelf: song.album_id.unwrap_or_default(),
            id: song.id,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserData {
    pub last_played_date: Option<Timestamp>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Words {
    #[serde(default, deserialize_with = "whole")]
    lyrics: Vec<Sung>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Sung {
    #[serde(default, deserialize_with = "lenient")]
    text: String,
    /// In ticks. No line has any when the words are not timed.
    #[serde(default, deserialize_with = "lenient")]
    start: Option<u64>,
}

impl From<Words> for Lyrics {
    fn from(words: Words) -> Self {
        let mut lines = words.lyrics;
        if lines.iter().all(|line| line.start.is_none()) {
            return Self::plain(lines.into_iter().map(|line| line.text));
        }
        lines.sort_by_key(|line| line.start);
        let timed = lines.into_iter().filter_map(|line| {
            let at = line.start? / TICKS_PER_MILLISECOND;
            Some((at, line.text))
        });
        Self::timed(timed.collect(), 0)
    }
}
