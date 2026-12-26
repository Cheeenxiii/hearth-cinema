//! The answers of Jellyfin 12.4.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use hearth_kit::http;
use hearth_kit::jellyfin::Server as Link;
use hearth_music::library::Clue;
use hearth_music::server::jellyfin::{APPLICATION, Server};
use hearth_music::server::{Error, Moment, Row, Server as _};
use jiff::Timestamp;
use serde_json::{Value, json};

use crate::server::{self, Request};
use crate::{Outcome, PICTURE, check_part, part, picture};

fn at(address: &str) -> Result<Server, serde_json::Error> {
    let session = serde_json::from_value(json!({ "viewer": "ada", "token": "key" }))?;
    Ok(Server::new(
        Link::new(APPLICATION, address, "device"),
        session,
    ))
}

/// A path with its query, and a body.
type Asked = Receiver<(String, Value)>;

/// Serves these answers to the listener. Gives what is asked, and with which
/// body.
fn serve(
    answer: impl Fn(&Request) -> (u16, Value) + Send + 'static,
) -> Result<(Server, Asked), Box<dyn std::error::Error>> {
    let (tell, asked) = mpsc::channel();
    let address = server::serve(move |request| {
        let target = format!("{}?{}", request.path, request.query);
        // The test may have ended.
        let _ = tell.send((target, request.body.clone()));
        if request.authorization.ends_with(r#"Token="key""#) {
            answer(request)
        } else {
            (401, Value::Null)
        }
    })?;
    Ok((at(&address)?, asked))
}

fn song(number: usize) -> Value {
    json!({
        "Id": format!("song{number}"), "Name": "Low tide", "Artists": ["Ada", "Bo"],
        "Album": "Tides", "AlbumId": "tides", "AlbumPrimaryImageTag": "red",
        "AlbumArtist": "Ada", "Genres": ["Jazz"], "IndexNumber": number,
        "ProductionYear": 2004, "RunTimeTicks": 1_850_000_000_u64, "ImageTags": {}
    })
}

#[test]
fn the_songs_are_read_a_page_at_a_time() -> Outcome {
    let (server, _) = serve(|request| {
        let start = request.query.split("startIndex=").nth(1);
        let start = start.and_then(|it| it.split('&').next()?.parse().ok());
        let songs = (start.unwrap_or(0)..603).take(500).map(song);
        (200, json!({ "Items": songs.collect::<Vec<_>>() }))
    })?;
    let songs = server.songs()?;
    assert_eq!(songs.len(), 603);
    let last = &songs[602];
    assert_eq!((&*last.id, &*last.title), ("song602", "Low tide"));
    assert_eq!(last.artist.as_deref(), Some("Ada, Bo"));
    assert_eq!(last.album.as_deref(), Some("Tides"));
    assert_eq!(last.album_artist.as_deref(), Some("Ada"));
    assert_eq!(last.genre.as_deref(), Some("Jazz"));
    assert_eq!((last.track, last.year), (Some(602), Some(2004)));
    assert_eq!(last.length, Duration::from_secs(185));
    assert_eq!(last.shelf, "tides");
    assert_eq!(last.cover.as_deref(), Some("tides/red"));
    Ok(())
}

#[test]
fn the_songs_played_lately_lead_to_their_albums() -> Outcome {
    let (server, asked) = serve(|_| (200, json!({ "Items": [song(2), song(1)] })))?;
    let clues = ["song2", "song1"].map(|id| Clue::Song(id.into()));
    assert_eq!(server.row(Row::PlayedLately)?, clues);
    assert!(
        asked
            .recv()?
            .0
            .contains("filters=IsPlayed&sortBy=DatePlayed")
    );
    Ok(())
}

#[test]
fn a_song_shows_its_own_cover_first() -> Outcome {
    let (server, _) = serve(|_| {
        let mut own = song(1);
        own["ImageTags"] = json!({ "Primary": "blue" });
        (200, json!({ "Items": [own, song(2)] }))
    })?;
    let songs = server.list()?;
    let covers: Vec<_> = songs.iter().filter_map(|it| it.cover.as_deref()).collect();
    assert_eq!(covers, ["song1/blue", "tides/red"]);
    Ok(())
}

#[test]
fn only_the_playlists_of_music_are_shown() -> Outcome {
    let (server, _) = serve(|_| {
        let playlists = json!([
            { "Id": "p1", "Name": "Sunday", "MediaType": "Audio" },
            { "Id": "p2", "Name": "Films", "MediaType": "Video" },
        ]);
        (200, json!({ "Items": playlists }))
    })?;
    let playlists = server.playlists()?;
    let titles: Vec<_> = playlists.iter().map(|it| &*it.title).collect();
    assert_eq!(titles, ["Sunday"]);
    Ok(())
}

#[test]
fn the_words_can_be_timed_or_missing() -> Outcome {
    let (server, _) = serve(|request| match &*request.path {
        "/Audio/timed/Lyrics" => (
            200,
            json!({ "Lyrics": [
            { "Text": "Two", "Start": 30_000_000 },
            { "Text": "Nobody knows when" },
            { "Text": null, "Start": 40_000_000 },
            { "Text": "One", "Start": 10_000_000 },
        ] }),
        ),
        "/Audio/plain/Lyrics" => (200, json!({ "Lyrics": [{ "Text": "One" }] })),
        _ => (404, Value::Null),
    })?;
    let one = Some(Duration::from_secs(1));
    let timed = server.lyrics("timed")?.ok_or("no words")?;
    assert_eq!(timed.lines().first().map(|line| line.at), one);
    assert_eq!(timed.sung_at(Duration::from_secs(2)), Some(0));
    let plain = server.lyrics("plain")?.ok_or("no words")?;
    assert_eq!(plain.sung_at(Duration::from_secs(2)), None);
    assert_eq!(server.lyrics("none")?, None);
    Ok(())
}

#[test]
fn a_cover_can_be_missing() -> Outcome {
    let missing = server::serve(|_| (404, Value::Null))?;
    assert_eq!(at(&missing)?.cover("tides/red", 300)?, None);
    let found = at(&picture()?)?.cover("tides/red", 300)?;
    assert_eq!(found.as_deref(), Some(PICTURE));
    Ok(())
}

#[test]
fn a_song_is_given_a_part_at_a_time() -> Outcome {
    check_part(&at(&part()?)?)?;
    // A portal, or the proxy of a server that is off.
    for status in [200, 404] {
        let server = at(&server::serve(move |_| (status, Value::Null))?)?;
        assert!(matches!(
            server.part("song1", 0, 4, None),
            Err(Error::Http(http::Error::AnotherServer))
        ));
    }
    Ok(())
}

#[test]
fn only_the_server_can_say_that_it_has_a_song_no_more() -> Outcome {
    let played = Moment::Played {
        since: Timestamp::UNIX_EPOCH,
        start_is_known: false,
    };
    let (server, _) = serve(|request| match &*request.path {
        "/Items" => (200, json!({ "Items": [] })),
        _ => (404, Value::Null),
    })?;
    let missing = server.tell_of("song1", played);
    assert!(matches!(missing, Err(Error::Http(http::Error::Missing))));
    let proxy = at(&server::serve(|_| (404, Value::Null))?)?.tell_of("song1", played);
    assert!(matches!(
        proxy,
        Err(Error::Http(http::Error::AnotherServer))
    ));
    Ok(())
}

#[test]
fn a_song_is_counted_once() -> Outcome {
    let (server, asked) = serve(|_| (200, json!({ "LastPlayedDate": "2026-01-02T00:00:00Z" })))?;
    server.tell_of("song1", Moment::Started)?;
    let start = json!({ "ItemId": "song1", "PositionTicks": 0 });
    assert_eq!(asked.recv()?, ("/Sessions/Playing?".to_owned(), start));
    let played = |since: &str, start_is_known| {
        since.parse::<Timestamp>().map(|since| Moment::Played {
            since,
            start_is_known,
        })
    };
    // The start has counted it.
    server.tell_of("song1", played("2026-01-03T00:00:00Z", true)?)?;
    for (since, last) in [("2026-01-01", "2026-01-02"), ("2026-01-03", "2026-01-03")] {
        server.tell_of("song1", played(&format!("{since}T00:00:00Z"), false)?)?;
        assert_eq!(asked.recv()?.0, "/UserItems/song1/UserData?userId=ada");
        let counted = format!("/UserPlayedItems/song1?userId=ada&datePlayed={last}T00%3A00%3A00Z");
        assert_eq!(asked.recv()?.0, counted);
    }
    server.tell_of("song1", Moment::Stopped(Duration::from_secs(2)))?;
    let place = json!({ "ItemId": "song1", "PositionTicks": 20_000_000 });
    assert_eq!(
        asked.recv()?,
        ("/Sessions/Playing/Stopped?".to_owned(), place)
    );
    Ok(())
}
