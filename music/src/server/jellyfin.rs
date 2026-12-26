//! The music of a Jellyfin server.

mod answers;

use hearth_kit::copying::Part;
use hearth_kit::http;
use hearth_kit::jellyfin::{Application, Session};
use jiff::Timestamp;
use serde_json::{Value, json};
use ureq::http::header::AUTHORIZATION;

use super::{
    Error, Moment, Playlist, Result, Row, SONGS_PER_REQUEST, all_pages, is_picture, is_said,
    picture,
};
use crate::library::{Clue, Song};
use crate::lyrics::Lyrics;
use answers::{Items, UserData, Words};

pub const APPLICATION: Application = Application {
    name: "Hearth Music",
    version: env!("CARGO_PKG_VERSION"),
};

/// The latest songs tell which albums are.
const SONGS_PER_ROW: usize = 500;

pub struct Server {
    server: hearth_kit::jellyfin::Server,
    session: Session,
}

impl Server {
    pub fn new(server: hearth_kit::jellyfin::Server, session: Session) -> Self {
        Self { server, session }
    }

    fn items(&self, query: &[(&str, &str)]) -> Result<Items> {
        let mut all = vec![("userId", &*self.session.viewer), ("recursive", "true")];
        all.extend(query);
        Ok(self.server.get("Items", &all, Some(&self.session))?)
    }

    /// The server counts a song as soon as it starts: this is for those that it
    /// was not told of. A later play stays the last one.
    fn count(&self, song: &str, since: Timestamp) -> Result<()> {
        let query = [("userId", &*self.session.viewer)];
        let path = format!("UserItems/{song}/UserData");
        let known = self.server.get(&path, &query, Some(&self.session));
        let known: UserData = self.checked(known)?;
        let last = known.last_played_date.map_or(since, |last| last.max(since));
        let last = last.to_string();
        let query = [query[0], ("datePlayed", &last)];
        self.post(&format!("UserPlayedItems/{song}"), &query, Value::Null)
    }

    /// It may be a proxy that says that something is missing, while the server is off.
    fn checked<T>(&self, answer: http::Result<T>) -> Result<T> {
        if let Err(http::Error::Missing) = answer {
            self.items(&[("limit", "0")]).map_err(|error| match error {
                Error::Http(http::Error::Missing) => http::Error::AnotherServer.into(),
                error => error,
            })?;
        }
        Ok(answer?)
    }

    fn post(&self, path: &str, query: &[(&str, &str)], body: Value) -> Result<()> {
        self.server
            .agent()
            .post(self.server.url(path))
            .query_pairs(query.iter().copied())
            .header(
                AUTHORIZATION,
                self.server.authorization(Some(&self.session)),
            )
            .send_json(body)
            .map_err(http::Error::from)?;
        Ok(())
    }
}

impl super::Server for Server {
    fn songs(&self) -> Result<Vec<Song>> {
        all_pages(|start| {
            let songs = self.items(&[
                ("includeItemTypes", "Audio"),
                ("fields", "Genres"),
                ("sortBy", "SortName"),
                ("startIndex", &start.to_string()),
                ("limit", &SONGS_PER_REQUEST.to_string()),
            ])?;
            Ok(songs.into())
        })
    }

    fn row(&self, row: Row) -> Result<Vec<Clue>> {
        let limit = SONGS_PER_ROW.to_string();
        let mut query = vec![
            ("includeItemTypes", "Audio"),
            ("sortOrder", "Descending"),
            ("limit", &limit),
        ];
        match row {
            Row::PlayedLately => query.extend([("filters", "IsPlayed"), ("sortBy", "DatePlayed")]),
            Row::AddedLately => query.push(("sortBy", "DateCreated")),
        }
        let songs = self.items(&query)?.items.into_iter();
        Ok(songs.map(|song| Clue::Song(song.id)).collect())
    }

    fn playlists(&self) -> Result<Vec<Playlist>> {
        let found = self.items(&[("includeItemTypes", "Playlist"), ("sortBy", "SortName")])?;
        let of_music = found
            .items
            .into_iter()
            .filter(|it| it.media_type == "Audio");
        Ok(of_music
            .map(|it| Playlist {
                id: it.id,
                title: it.name,
            })
            .collect())
    }

    fn playlist(&self, id: &str) -> Result<Vec<Song>> {
        let songs: Items = self.server.get(
            &format!("Playlists/{id}/Items"),
            &[("userId", &self.session.viewer), ("fields", "Genres")],
            Some(&self.session),
        )?;
        Ok(songs.into())
    }

    fn list(&self) -> Result<Vec<Song>> {
        let songs = self.items(&[
            ("includeItemTypes", "Audio"),
            ("filters", "IsFavorite"),
            ("fields", "Genres"),
            ("sortBy", "SortName"),
        ])?;
        Ok(songs.into())
    }

    fn put_in_list(&self, song: &str, is_in: bool) -> Result<()> {
        let path = format!("UserFavoriteItems/{song}");
        let query = [("userId", &*self.session.viewer)];
        if is_in {
            return self.post(&path, &query, Value::Null);
        }
        self.server
            .agent()
            .delete(self.server.url(&path))
            .query_pairs(query)
            .header(
                AUTHORIZATION,
                self.server.authorization(Some(&self.session)),
            )
            .call()
            .map_err(http::Error::from)?;
        Ok(())
    }

    fn lyrics(&self, song: &str) -> Result<Option<Lyrics>> {
        let path = format!("Audio/{song}/Lyrics");
        match self.server.get::<Words>(&path, &[], Some(&self.session)) {
            Err(http::Error::Missing) => Ok(None),
            words => Ok(Some(words?.into())),
        }
    }

    fn cover(&self, name: &str, width: u32) -> Result<Option<Vec<u8>>> {
        let (item, tag) = name.split_once('/').unwrap_or((name, ""));
        let answer = self
            .server
            .agent()
            .get(self.server.url(&format!("Items/{item}/Images/Primary")))
            .query_pairs([("tag", tag), ("maxWidth", &width.to_string())])
            .call()
            .map_err(http::Error::from);
        match answer {
            Err(http::Error::Missing) => Ok(None),
            answer => {
                let answer = answer?;
                // What stands before the server may answer in its place.
                if is_said(&answer) {
                    return Err(http::Error::Starting.into());
                }
                Ok(if is_picture(&answer) {
                    Some(picture(answer)?)
                } else {
                    None
                })
            }
        }
    }

    fn tell_of(&self, song: &str, moment: Moment) -> Result<()> {
        match moment {
            // Without a place, the server counts the song again when it closes the
            // session.
            Moment::Started => self.post(
                "Sessions/Playing",
                &[],
                json!({ "ItemId": song, "PositionTicks": 0 }),
            ),
            Moment::Stopped(place) => self.post(
                "Sessions/Playing/Stopped",
                &[],
                json!({ "ItemId": song, "PositionTicks": answers::ticks(place) }),
            ),
            Moment::Played {
                start_is_known: true,
                ..
            } => Ok(()),
            Moment::Played { since, .. } => self.count(song, since),
        }
    }

    /// The server gives it to anyone who knows its name.
    fn address_of(&self, song: &str) -> String {
        self.server.url(&format!("Audio/{song}/stream?static=true"))
    }

    fn part(&self, song: &str, start: u64, length: u64, version: Option<&str>) -> Result<Part> {
        let request = self.server.agent().get(self.address_of(song));
        let answer = Part::request(request, start, length, version).call();
        let answer = self.checked(answer.map_err(http::Error::from))?;
        if is_said(&answer) {
            return Err(http::Error::AnotherServer.into());
        }
        Ok(answer.try_into()?)
    }
}
