//! The answers of the server, as the protocol writes them.

use std::time::Duration;

use hearth_kit::http;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use ureq::{Body, http::Response};

use super::super::{Error, Result, lenient, whole};
use crate::library;
use crate::lyrics::Lyrics;

#[derive(Deserialize)]
struct Envelope<T> {
    #[serde(rename = "subsonic-response")]
    answer: Answer<T>,
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum Answer<T> {
    Ok(T),
    Failed { error: Failure },
}

#[derive(Deserialize)]
struct Failure {
    code: u32,
    #[serde(default)]
    message: String,
}

/// Takes what was asked out of an answer.
pub fn open<T: DeserializeOwned>(answer: Response<Body>) -> Result<T> {
    let envelope: Envelope<T> = match http::read(answer) {
        Err(http::Error::Failed(ureq::Error::Json(_))) => {
            return Err(http::Error::AnotherServer.into());
        }
        envelope => envelope?,
    };
    match envelope.answer {
        Answer::Ok(asked) => Ok(asked),
        Answer::Failed { error } => Err(match error.code {
            41 | 42 => Error::NoTokens,
            40 | 43 | 44 => http::Error::Refused.into(),
            50 => http::Error::Forbidden.into(),
            70 => http::Error::Missing.into(),
            code => Error::Failed {
                code,
                message: error.message,
            },
        }),
    }
}

#[derive(Deserialize)]
struct Presentation {
    #[serde(rename = "subsonic-response")]
    server: Presented,
}

#[derive(Deserialize)]
struct Presented {
    #[serde(rename = "type", default, deserialize_with = "lenient")]
    kind: Option<String>,
}

/// What the server calls itself, whether or not it lets anyone in.
pub fn name(answer: Response<Body>) -> http::Result<String> {
    let presented: Presentation = match http::read(answer) {
        Err(http::Error::Failed(ureq::Error::Json(_))) => return Err(http::Error::AnotherServer),
        presented => presented?,
    };
    let kind = presented.server.kind.unwrap_or_default();
    let mut letters = kind.chars();
    Ok(match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => "Subsonic".to_owned(),
    })
}

#[derive(Deserialize)]
pub struct Done {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    #[serde(default, deserialize_with = "lenient")]
    pub search_result3: Songs,
}

#[derive(Default, Deserialize)]
pub struct Songs {
    #[serde(default, deserialize_with = "whole")]
    pub song: Vec<Song>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    id: String,
    title: String,
    #[serde(default, deserialize_with = "lenient")]
    artist: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    album: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    album_id: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    display_album_artist: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    genre: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    disc_number: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    track: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    year: Option<u32>,
    #[serde(default, deserialize_with = "lenient")]
    cover_art: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    duration: u64,
}

impl From<Song> for library::Song {
    fn from(song: Song) -> Self {
        let text = |text: Option<String>| text.filter(|it| !it.is_empty());
        let number = |number: Option<u32>| number.filter(|&it| it > 0);
        Self {
            id: song.id,
            title: song.title,
            artist: text(song.artist),
            album: text(song.album),
            album_artist: text(song.display_album_artist),
            genre: text(song.genre),
            disc: number(song.disc_number),
            track: number(song.track),
            year: number(song.year),
            length: Duration::from_secs(song.duration),
            cover: text(song.cover_art),
            shelf: song.album_id.unwrap_or_default(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumList {
    #[serde(default, deserialize_with = "lenient")]
    pub album_list2: Albums,
}

#[derive(Default, Deserialize)]
pub struct Albums {
    #[serde(default, deserialize_with = "whole")]
    pub album: Vec<Album>,
}

#[derive(Deserialize)]
pub struct Album {
    pub id: String,
}

#[derive(Deserialize)]
pub struct Starred {
    #[serde(default, deserialize_with = "lenient")]
    pub starred2: Songs,
}

#[derive(Deserialize)]
pub struct Playlists {
    #[serde(default, deserialize_with = "lenient")]
    pub playlists: Names,
}

#[derive(Default, Deserialize)]
pub struct Names {
    #[serde(default, deserialize_with = "whole")]
    pub playlist: Vec<Name>,
}

#[derive(Deserialize)]
pub struct Name {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
pub struct Playlist {
    pub playlist: Entries,
}

#[derive(Deserialize)]
pub struct Entries {
    #[serde(default, deserialize_with = "whole")]
    pub entry: Vec<Song>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsList {
    #[serde(default, deserialize_with = "lenient")]
    pub lyrics_list: Words,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Words {
    #[serde(default, deserialize_with = "whole")]
    pub structured_lyrics: Vec<Structured>,
}

#[derive(Deserialize)]
pub struct Structured {
    pub synced: bool,
    /// How much sooner the words come, in milliseconds.
    #[serde(default, deserialize_with = "lenient")]
    offset: i64,
    #[serde(default, deserialize_with = "whole")]
    line: Vec<Sung>,
}

#[derive(Deserialize)]
struct Sung {
    /// In milliseconds.
    #[serde(default, deserialize_with = "lenient")]
    start: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    value: String,
}

impl From<Structured> for Lyrics {
    fn from(words: Structured) -> Self {
        let lines = words.line.into_iter();
        let lines = lines.map(|line| (line.start.filter(|_| words.synced), line.value));
        Self::gather(lines.collect(), words.offset)
    }
}
