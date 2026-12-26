//! The answers of Navidrome 0.66.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use hearth_kit::http;
use hearth_music::library::Clue;
use hearth_music::server::subsonic::{Account, Server};
use hearth_music::server::{Error, Moment, Playlist, Row, Server as _};
use jiff::Timestamp;
use serde_json::{Value, json};

use crate::{Outcome, PICTURE, check_part, part, picture, server};

fn at(address: &str) -> Server {
    Server::new(Account::new(address, "Ada & Bo", "secret"))
}

/// Serves these answers, by method. Gives what is asked, without what lets the
/// listener in.
fn serve(
    answer: impl Fn(&str, &str) -> Value + Send + 'static,
) -> std::io::Result<(Server, Receiver<String>)> {
    let (tell, asked) = mpsc::channel();
    let address = server::serve(move |request| {
        let method = request.path.trim_start_matches("/rest/");
        let (account, wish) = request.query.split_once("&f=json").unwrap_or_default();
        // The test may have ended.
        let _ = tell.send(format!("{method}{wish}"));
        if account.starts_with("u=Ada+%26+Bo&t=") {
            (200, answer(method, wish))
        } else {
            (200, failure(40))
        }
    })?;
    Ok((at(&address), asked))
}

fn success(name: &str, content: Value) -> Value {
    json!({ "subsonic-response": { "status": "ok", "version": "1.16.1", name: content } })
}

fn failure(code: u32) -> Value {
    json!({ "subsonic-response": {
        "status": "failed", "error": { "code": code, "message": "No" }
    } })
}

fn song(number: usize) -> Value {
    json!({
        "id": format!("song{number}"), "title": "Low tide", "artist": "Ada", "album": "Tides",
        "albumId": "tides", "coverArt": "al-tides", "displayAlbumArtist": "", "track": number, "year": 2004,
        "duration": 185, "genre": "Jazz"
    })
}

#[test]
fn the_songs_are_read_a_page_at_a_time() -> Outcome {
    // This server never gives more than 100, and counts one that it leaves out.
    let (server, _) = serve(|_, wish| {
        let offset = wish.rsplit_once("songOffset=").map(|it| it.1.parse());
        let first = offset.and_then(Result::ok).unwrap_or(0);
        let songs = (first..250.min(first + 100)).filter(|&it| it != 7);
        success(
            "searchResult3",
            json!({ "song": songs.map(song).collect::<Vec<_>>() }),
        )
    })?;
    let songs = server.songs()?;
    assert_eq!(songs.len(), 249);
    let last = &songs[248];
    assert_eq!((&*last.id, &*last.title), ("song249", "Low tide"));
    assert_eq!(last.artist.as_deref(), Some("Ada"));
    assert_eq!(last.album.as_deref(), Some("Tides"));
    assert_eq!(last.album_artist, None);
    assert_eq!((last.track, last.year), (Some(249), Some(2004)));
    assert_eq!(last.length, Duration::from_secs(185));
    assert_eq!(last.shelf, "tides");
    assert_eq!(last.cover.as_deref(), Some("al-tides"));
    Ok(())
}

#[test]
fn a_server_that_always_gives_the_same_page_comes_to_an_end() -> Outcome {
    let (server, _) = serve(|_, _| success("searchResult3", json!({ "song": [song(1)] })))?;
    assert_eq!(server.songs()?.len(), 1);
    Ok(())
}

#[test]
fn a_song_written_wrong_does_not_lose_the_others() -> Outcome {
    let mut odd = song(1);
    odd["duration"] = Value::Null;
    odd["year"] = json!(-1);
    odd["track"] = json!("3");
    let songs = json!([odd, { "title": "Without a name" }, song(2)]);
    let (server, _) = serve(move |_, _| success("searchResult3", json!({ "song": songs })))?;
    let songs = server.songs()?;
    let ids: Vec<_> = songs.iter().map(|song| &*song.id).collect();
    assert_eq!(ids, ["song1", "song2"]);
    assert_eq!((songs[0].year, songs[0].length), (None, Duration::ZERO));
    Ok(())
}

#[test]
fn an_empty_library_has_no_song() -> Outcome {
    let (server, _) = serve(|_, _| success("searchResult3", Value::Null))?;
    assert_eq!(server.songs()?, []);
    Ok(())
}

#[test]
fn rows_playlists_and_the_list_are_read() -> Outcome {
    let (server, asked) = serve(|method, _| match method {
        "getAlbumList2" => success("albumList2", json!({ "album": [{ "id": "tides" }] })),
        "getPlaylists" => success(
            "playlists",
            json!({ "playlist": [{ "id": "p0", "name": null }, { "id": "p1", "name": "Sunday" }] }),
        ),
        "getPlaylist" => success(
            "playlist",
            json!({ "id": "p1", "entry": [song(1), song(1)] }),
        ),
        _ => success("starred2", json!({ "song": [song(2)] })),
    })?;
    assert_eq!(
        server.row(Row::PlayedLately)?,
        [Clue::Shelf("tides".into())]
    );
    assert_eq!(asked.recv()?, "getAlbumList2&type=recent&size=20");
    let sunday = Playlist {
        id: "p1".into(),
        title: "Sunday".into(),
    };
    assert_eq!(server.playlists()?, [sunday]);
    assert_eq!(server.playlist("p1")?.len(), 2);
    assert_eq!(server.list()?[0].id, "song2");
    Ok(())
}

#[test]
fn the_timed_words_come_first() -> Outcome {
    let (server, _) = serve(|_, _| {
        success(
            "lyricsList",
            json!({ "structuredLyrics": [
                { "synced": false, "line": [{ "value": "One" }] },
                { "synced": true, "offset": 500, "line": [
                    { "start": 1500, "value": "One" }, { "value": "Nobody knows when" }
                ] },
            ] }),
        )
    })?;
    let words = server.lyrics("song1")?.ok_or("no words")?;
    assert_eq!(words.lines()[0].at, Duration::from_secs(1));
    assert_eq!(words.sung_at(Duration::from_secs(2)), Some(0));
    Ok(())
}

#[test]
fn a_song_can_have_no_words_and_no_cover() -> Outcome {
    let (server, _) = serve(|method, _| match method {
        "getCoverArt" => failure(70),
        _ => success("lyricsList", json!({ "structuredLyrics": null })),
    })?;
    assert_eq!(server.lyrics("song1")?, None);
    assert_eq!(server.cover("al-tides", 300)?, None);
    let server = at(&picture()?);
    assert_eq!(server.cover("al-tides", 300)?.as_deref(), Some(PICTURE));
    Ok(())
}

#[test]
fn a_song_is_given_a_part_at_a_time() -> Outcome {
    check_part(&at(&part()?))?;
    let (server, _) = serve(|_, _| failure(70))?;
    let missing = server.part("song1", 0, 4, None);
    assert!(matches!(missing, Err(Error::Http(http::Error::Missing))));
    // A portal, or the proxy of a server that is off.
    for status in [200, 404] {
        let server = at(&server::serve(move |_| (status, Value::Null))?);
        assert!(matches!(
            server.part("song1", 0, 4, None),
            Err(Error::Http(http::Error::AnotherServer))
        ));
    }
    Ok(())
}

#[test]
fn the_server_is_told_what_is_played_and_listed() -> Outcome {
    let (server, asked) = serve(|_, _| success("nothing", json!({})))?;
    let since = Timestamp::from_second(60)?;
    server.tell_of("song1", Moment::Started)?;
    server.tell_of("song1", Moment::Stopped(Duration::ZERO))?;
    server.tell_of(
        "song1",
        Moment::Played {
            since,
            start_is_known: true,
        },
    )?;
    server.put_in_list("song1", true)?;
    server.put_in_list("song1", false)?;
    let told: Vec<_> = asked.iter().take(4).collect();
    let expected = [
        "scrobble&id=song1&submission=false",
        "scrobble&id=song1&time=60000",
        "star&id=song1",
        "unstar&id=song1",
    ];
    assert_eq!(told, expected);
    Ok(())
}

#[test]
fn only_the_server_can_say_that_it_has_a_song_no_more() -> Outcome {
    let played = Moment::Played {
        since: Timestamp::UNIX_EPOCH,
        start_is_known: false,
    };
    let (server, _) = serve(|_, _| failure(70))?;
    let missing = server.tell_of("song1", played);
    assert!(matches!(missing, Err(Error::Http(http::Error::Missing))));
    let proxy = at(&server::serve(|_| (404, Value::Null))?).tell_of("song1", played);
    assert!(matches!(
        proxy,
        Err(Error::Http(http::Error::AnotherServer))
    ));
    Ok(())
}

#[test]
fn what_goes_wrong_is_told_apart() -> Outcome {
    let greet =
        |answer: Value| Ok::<_, std::io::Error>(serve(move |_, _| answer.clone())?.0.greet());
    let refused = greet(failure(40))?;
    assert!(matches!(refused, Err(Error::Http(http::Error::Refused))));
    assert!(matches!(greet(failure(41))?, Err(Error::NoTokens)));
    let other = greet(json!({ "name": "something else" }))?;
    assert!(matches!(
        other,
        Err(Error::Http(http::Error::AnotherServer))
    ));
    let page = at(&server::serve(|_| (404, Value::Null))?).greet();
    assert!(matches!(page, Err(Error::Http(http::Error::AnotherServer))));
    Ok(())
}

#[test]
fn an_address_that_leads_nowhere_does_not_tell_the_token() {
    for address in ["", "/music", "//home"] {
        let greeted = at(address).greet();
        assert!(
            matches!(greeted, Err(Error::Http(http::Error::AnotherServer))),
            "{greeted:?}"
        );
    }
}

#[test]
fn the_token_is_that_of_the_protocol() {
    // The password never leaves, and two accounts do not share their salt.
    let [one, other] = [(); 2].map(|()| at("http://home/").address_of("a song"));
    assert!(
        one.starts_with("http://home/rest/stream?u=Ada+%26+Bo&t="),
        "{one}"
    );
    assert!(one.ends_with("&f=json&id=a+song&format=raw"), "{one}");
    assert!(!one.contains("secret"));
    assert_ne!(one, other);
}
