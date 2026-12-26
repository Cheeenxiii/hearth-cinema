//! What a server that speaks the OpenSubsonic protocol knows, in the
//! application's own words. Nothing else speaks to it, nor reads its vocabulary.

mod answers;

use hearth_kit::address::{addresses, first};
use hearth_kit::copying::Part;
use hearth_kit::http;
use md5::{Digest, Md5};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ureq::http::Response;
use ureq::{Agent, Body, ResponseExt};
use url::form_urlencoded::Serializer;

use super::{
    Error, Moment, Playlist, Result, Row, SONGS_PER_REQUEST, all_pages, is_picture, is_said,
    picture,
};
use crate::library::{ALBUMS_PER_ROW, Clue, Song};
use crate::lyrics::Lyrics;

/// The version of the protocol that brought the tokens.
const PROTOCOL: &str = "1.13.0";
const CLIENT: &str = "Hearth Music";
/// The port of Navidrome when it was given none.
const USUAL_PORT: u16 = 4533;
const PING: &str = "/rest/ping";

/// A server that answered, before anyone signs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub address: String,
    /// What it calls itself: "Navidrome".
    pub name: String,
}

/// The server at an address as someone types it.
pub fn at(typed: &str) -> http::Result<Found> {
    let agent = http::agent();
    first(addresses(typed, USUAL_PORT).iter().map(|address| {
        let ping = agent.get(format!("{address}{PING}"));
        let ping = ping.query_pairs([("v", PROTOCOL), ("c", CLIENT), ("f", "json")]);
        let answer = ping.call()?;
        // The address may have led to another one.
        let whole = answer.get_uri().to_string();
        let (address, _) = whole.split_once(PING).ok_or(http::Error::AnotherServer)?;
        Ok(Found {
            address: address.to_owned(),
            name: answers::name(answer)?,
        })
    }))
}

/// What lets a listener in again. It does not hold the password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub address: String,
    pub name: String,
    salt: String,
    token: String,
}

impl Account {
    pub fn new(address: &str, name: &str, password: &str) -> Self {
        let salt = format!("{:032x}", rand::random::<u128>());
        let token = Md5::digest(format!("{password}{salt}"));
        Self {
            address: address.trim_end_matches('/').to_owned(),
            name: name.to_owned(),
            salt,
            token: token.iter().map(|byte| format!("{byte:02x}")).collect(),
        }
    }
}

/// Servers that do not follow OpenSubsonic, where an empty search finds
/// everything, seem empty.
pub struct Server {
    agent: Agent,
    account: Account,
}

impl Server {
    pub fn new(account: Account) -> Self {
        Self {
            agent: http::agent(),
            account,
        }
    }

    pub fn account(&self) -> &Account {
        &self.account
    }

    /// Whether the listener is let in.
    pub fn greet(&self) -> Result<()> {
        self.tell("ping", &[])
    }

    fn tell(&self, method: &str, query: &[(&str, &str)]) -> Result<()> {
        let answer = self.call(method, query).map_err(|error| match error {
            Error::Http(error) => unless_missing(error).into(),
            error => error,
        })?;
        answers::open::<answers::Done>(answer).map(|_| ())
    }

    fn ask<T: DeserializeOwned>(&self, method: &str, query: &[(&str, &str)]) -> Result<T> {
        answers::open(self.call(method, query)?)
    }

    fn call(&self, method: &str, query: &[(&str, &str)]) -> Result<Response<Body>> {
        let answer = self.agent.get(self.address_for(method, query)).call();
        Ok(answer.map_err(without_address)?)
    }

    fn address_for(&self, method: &str, query: &[(&str, &str)]) -> String {
        let Account {
            address,
            name,
            salt,
            token,
        } = &self.account;
        let query = Serializer::new(String::new())
            .extend_pairs([("u", &**name), ("t", token), ("s", salt)])
            .extend_pairs([("v", PROTOCOL), ("c", CLIENT), ("f", "json")])
            .extend_pairs(query)
            .finish();
        format!("{address}/rest/{method}?{query}")
    }
}

/// The server itself says in its answer that it does not have a song.
fn unless_missing(error: http::Error) -> http::Error {
    match error {
        http::Error::Missing => http::Error::AnotherServer,
        error => error,
    }
}

/// The error, unless it would write the address down, with the token in it.
fn without_address(error: ureq::Error) -> http::Error {
    match error {
        ureq::Error::BadUri(_) => http::Error::AnotherServer,
        error => error.into(),
    }
}

impl super::Server for Server {
    fn songs(&self) -> Result<Vec<Song>> {
        all_pages(|start| {
            let found: answers::Search = self.ask(
                "search3",
                &[
                    ("query", ""),
                    ("artistCount", "0"),
                    ("albumCount", "0"),
                    ("songCount", &SONGS_PER_REQUEST.to_string()),
                    ("songOffset", &start.to_string()),
                ],
            )?;
            Ok(found
                .search_result3
                .song
                .into_iter()
                .map(Song::from)
                .collect())
        })
    }

    fn row(&self, row: Row) -> Result<Vec<Clue>> {
        let kind = match row {
            Row::PlayedLately => "recent",
            Row::AddedLately => "newest",
        };
        let size = ALBUMS_PER_ROW.to_string();
        let found: answers::AlbumList =
            self.ask("getAlbumList2", &[("type", kind), ("size", &size)])?;
        let albums = found.album_list2.album;
        Ok(albums
            .into_iter()
            .map(|album| Clue::Shelf(album.id))
            .collect())
    }

    fn playlists(&self) -> Result<Vec<Playlist>> {
        let found: answers::Playlists = self.ask("getPlaylists", &[])?;
        let playlists = found.playlists.playlist.into_iter();
        Ok(playlists
            .map(|it| Playlist {
                id: it.id,
                title: it.name,
            })
            .collect())
    }

    fn playlist(&self, id: &str) -> Result<Vec<Song>> {
        let found: answers::Playlist = self.ask("getPlaylist", &[("id", id)])?;
        Ok(found.playlist.entry.into_iter().map(Song::from).collect())
    }

    fn list(&self) -> Result<Vec<Song>> {
        let found: answers::Starred = self.ask("getStarred2", &[])?;
        Ok(found.starred2.song.into_iter().map(Song::from).collect())
    }

    fn put_in_list(&self, song: &str, is_in: bool) -> Result<()> {
        self.tell(if is_in { "star" } else { "unstar" }, &[("id", song)])
    }

    fn lyrics(&self, song: &str) -> Result<Option<Lyrics>> {
        let found: answers::LyricsList = match self.ask("getLyricsBySongId", &[("id", song)]) {
            // The song has none, or the server does not know what words are.
            Err(Error::Http(http::Error::Missing)) => return Ok(None),
            found => found?,
        };
        let mut found = found.lyrics_list.structured_lyrics;
        let timed = found.iter().position(|it| it.synced).unwrap_or(0);
        Ok((!found.is_empty()).then(|| found.swap_remove(timed).into()))
    }

    fn cover(&self, name: &str, width: u32) -> Result<Option<Vec<u8>>> {
        let width = width.to_string();
        let found = self
            .call("getCoverArt", &[("id", name), ("size", &width)])
            .and_then(|answer| {
                if is_picture(&answer) {
                    return Ok(Some(picture(answer)?));
                }
                // One that is not there is answered in words.
                answers::open::<answers::Done>(answer).map(|_| None)
            });
        match found {
            Err(Error::Http(http::Error::Missing)) => Ok(None),
            found => found,
        }
    }

    fn tell_of(&self, song: &str, moment: Moment) -> Result<()> {
        match moment {
            Moment::Started => self.tell("scrobble", &[("id", song), ("submission", "false")]),
            Moment::Played { since, .. } => {
                let time = since.as_millisecond().to_string();
                self.tell("scrobble", &[("id", song), ("time", &time)])
            }
            Moment::Stopped(_) => Ok(()),
        }
    }

    fn address_of(&self, song: &str) -> String {
        self.address_for("stream", &[("id", song), ("format", "raw")])
    }

    fn part(&self, song: &str, start: u64, length: u64, version: Option<&str>) -> Result<Part> {
        let request = self.agent.get(self.address_of(song));
        let answer = Part::request(request, start, length, version).call();
        let answer = answer.map_err(|error| unless_missing(without_address(error)))?;
        if is_said(&answer) {
            // It tells why there is no song.
            answers::open::<answers::Done>(answer)?;
            return Err(http::Error::AnotherServer.into());
        }
        Ok(answer.try_into()?)
    }
}
