//! Copies songs from a server that gives them as Navidrome does, and that goes away
//! in the middle.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use hearth_controller::buttons::Button;
use hearth_music::browsing::{About, Action, Entry, Of, Section, Spot, Target};
use hearth_music::downloads::{Copies, Downloads, Progress};
use hearth_music::library::Song;
use hearth_music::options::{Choice, Deed};
use hearth_music::records::{Listing, Records};
use hearth_music::server::account::Account;
use hearth_music::server::subsonic;
use hearth_music::sources::{Kept, Place, Sources, Told};
use hearth_music::stage::{self, News, Notice, Question, Stage};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PATIENCE: Duration = Duration::from_secs(20);

/// What the server does, which a test may change at any time.
#[derive(Default)]
struct Shelf {
    /// `None` when it has the songs no more.
    song: Option<Vec<u8>>,
    /// Changes with the song. Some servers tell none.
    version: Option<String>,
    /// It hangs up after this many bytes of a song, once.
    cut_after: Option<usize>,
    /// It gives the songs slowly enough to be stopped.
    is_slow: bool,
    /// Another page answers in its place.
    is_hidden: bool,
    /// It lets nobody in.
    is_closed: bool,
    /// It tells this size for the songs, whatever it has.
    told_size: Option<u64>,
    /// What was asked: the covers by their names, and the songs with where from.
    asked: Vec<String>,
}

type SharedShelf = Arc<Mutex<Shelf>>;

fn lock(shelf: &SharedShelf) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(shelf: &SharedShelf) -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}", listener.local_addr()?);
    let shelf = Arc::clone(shelf);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // A client that leaves early fails its own test.
            let _ = reply(stream, &shelf);
        }
    });
    Ok(address)
}

fn give(stream: &mut TcpStream, kind: &str, content: &str) -> std::io::Result<()> {
    let length = content.len();
    write!(
        stream,
        "HTTP/1.1 200 \r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\
         Connection: close\r\n\r\n{content}"
    )
}

fn reply(mut stream: TcpStream, shelf: &SharedShelf) -> std::io::Result<()> {
    let (mut target, mut range, mut version) = (String::new(), 0..0, None);
    for line in BufReader::new(stream.try_clone()?).lines() {
        let line = line?;
        let Some((name, value)) = line.split_once(": ") else {
            if line.is_empty() {
                break;
            }
            target = line.split(' ').nth(1).unwrap_or_default().to_owned();
            continue;
        };
        match name.to_ascii_lowercase().as_str() {
            "range" => {
                let mut ends = value.trim_start_matches("bytes=").split('-');
                let mut end = || ends.next()?.parse::<usize>().ok();
                range = end().unwrap_or_default()..end().unwrap_or_default() + 1;
            }
            "if-range" => version = Some(value.to_owned()),
            _ => {}
        }
    }
    if lock(shelf).is_hidden {
        return give(&mut stream, "text/html", "Sign in to the hotel");
    }
    if lock(shelf).is_closed {
        lock(shelf).asked.push("nothing".to_owned());
        return write!(
            stream,
            "HTTP/1.1 401 \r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
    let (path, query) = target.split_once('?').unwrap_or_default();
    let id = query
        .split("&id=")
        .nth(1)
        .and_then(|it| it.split('&').next());
    let id = id.unwrap_or_default();
    let answer = |status: &str, name: &str, content: Value| {
        json!({ "subsonic-response": { "status": status, name: content } }).to_string()
    };
    match path {
        "/rest/stream" => give_song(&mut stream, shelf, id, range, version),
        "/rest/getCoverArt" => {
            lock(shelf).asked.push(id.to_owned());
            give(&mut stream, "image/jpeg", "a cover")
        }
        "/rest/getLyricsBySongId" => {
            let line = json!({ "start": 1000, "value": "La la" });
            let words = json!({ "structuredLyrics": [{ "synced": true, "line": [line] }] });
            let words = answer("ok", "lyricsList", words);
            give(&mut stream, "application/json", &words)
        }
        "/rest/search3" => {
            let songs = ["one", "two"]
                .map(|id| json!({ "id": id, "title": id, "album": "Tides", "albumId": "tides" }));
            let is_first = query.contains("songOffset=0");
            let songs = if is_first { &songs[..] } else { &[] };
            let songs = answer("ok", "searchResult3", json!({ "song": songs }));
            give(&mut stream, "application/json", &songs)
        }
        _ => {
            let error = answer("failed", "error", json!({ "code": 0 }));
            give(&mut stream, "application/json", &error)
        }
    }
}

fn give_song(
    stream: &mut TcpStream,
    shelf: &SharedShelf,
    id: &str,
    range: Range<usize>,
    asked: Option<String>,
) -> std::io::Result<()> {
    let (song, version, told_size, cut_after, is_slow) = {
        let mut shelf = lock(shelf);
        shelf.asked.push(format!("{id} from {}", range.start));
        let cut_after = shelf.cut_after.take();
        (
            shelf.song.clone(),
            shelf.version.clone(),
            shelf.told_size,
            cut_after,
            shelf.is_slow,
        )
    };
    let Some(song) = song else {
        let error = r#"{"subsonic-response":{"status":"failed","error":{"code":70}}}"#;
        return give(stream, "application/json", error);
    };
    let is_same = asked.is_none() || asked == version;
    let part = if is_same {
        range.start..range.end.min(song.len())
    } else {
        0..song.len()
    };
    if is_same {
        let size = told_size.unwrap_or(song.len() as u64);
        let (start, end) = (part.start, part.end - 1);
        write!(
            stream,
            "HTTP/1.1 206 \r\nContent-Range: bytes {start}-{end}/{size}\r\n"
        )?;
    } else {
        write!(stream, "HTTP/1.1 200 \r\n")?;
    }
    let length = part.len();
    if let Some(version) = version {
        write!(stream, "Last-Modified: {version}\r\n")?;
    }
    write!(
        stream,
        "Content-Type: audio/flac\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    )?;
    let until = cut_after.map_or(part.end, |cut| part.end.min(part.start + cut));
    for part in song[part.start..until].chunks(64 << 10) {
        stream.write_all(part)?;
        if is_slow {
            thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(())
}

fn sound(seed: usize) -> Vec<u8> {
    (0..3_000_000).map(|at| ((at * seed) >> 7) as u8).collect()
}

fn shelf(song: Vec<u8>) -> SharedShelf {
    Arc::new(Mutex::new(Shelf {
        song: Some(song),
        version: Some("Monday".to_owned()),
        ..Shelf::default()
    }))
}

/// One of an album, which all have a cover of their own there, the same.
fn song(id: &str) -> Song {
    Song {
        id: id.to_owned(),
        title: "Low tide".to_owned(),
        album: Some("Tides".to_owned()),
        length: Duration::from_millis(185_500),
        cover: Some(format!("cover-{id}")),
        ..Song::default()
    }
}

fn account_of(listener: &str, address: &str) -> serde_json::Result<Account> {
    let server = subsonic::Account::new(address, listener, "secret");
    serde_json::from_value(json!({
        "server": "Navidrome", "name": listener, "access": { "subsonic": server }
    }))
}

fn account(address: &str) -> serde_json::Result<Account> {
    account_of("Ada", address)
}

fn open(directory: &Path, account: &Account) -> std::io::Result<Downloads> {
    let downloads = Downloads::new(directory.to_owned(), || {})?;
    downloads.be(Some(account));
    Ok(downloads)
}

fn progress(downloads: &Downloads, song: &str) -> Option<Progress> {
    downloads.copies().progress([song])
}

fn is_done(downloads: &Downloads, song: &str) -> bool {
    progress(downloads, song) == Some(Progress::Done)
}

fn is_begun(downloads: &Downloads, song: &str) -> bool {
    matches!(progress(downloads, song), Some(Progress::Copying(part)) if part > 0.2)
}

fn wait(is_there: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_there() {
        assert!(start.elapsed() < PATIENCE, "nothing comes");
        thread::sleep(Duration::from_millis(5));
    }
}

fn remove(downloads: &Downloads, songs: &[&str]) {
    downloads.remove(songs.iter().map(|&song| song.to_owned()).collect());
}

/// What is in a directory of the only listener.
fn kept(directory: &Path, name: &str) -> Vec<PathBuf> {
    let paths = |directory: &Path| {
        let entries = fs::read_dir(directory).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    let listeners = paths(directory);
    assert!(listeners.len() < 2);
    let listener = listeners.first().map(|it| paths(&it.join(name)));
    listener.unwrap_or_default()
}

/// The content of the file that plays.
fn heard(downloads: &Downloads, song: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let copy = downloads.copies().of(song).ok_or("the song is not here")?;
    Ok(fs::read(copy.file)?)
}

#[test]
fn a_song_goes_on_where_it_was_cut_and_plays_without_the_server() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).cut_after = Some(1_000_000);
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    downloads.add(vec![song("one")]);
    assert!(downloads.copies().of("one").is_none());
    wait(|| is_done(&downloads, "one"));
    let asked = ["cover-one", "one from 0", "one from 1000000"];
    assert_eq!(lock(&shelf).asked, asked);
    drop(downloads);

    // Another run of the application, without the server.
    lock(&shelf).song = None;
    let downloads = open(directory.path(), &account)?;
    let copies = downloads.copies();
    wait(|| is_done(&downloads, "one"));
    assert_eq!(copies.songs(&account), [song("one")]);
    assert_eq!(heard(&downloads, "one")?, sound(7));
    let copy = copies.of("one").ok_or("the song is not here")?;
    let words = copy.lyrics()?.ok_or("no words")?;
    assert_eq!(words.lines()[0].at, Duration::from_secs(1));
    let cover = copies.cover("cover-one").ok_or("no cover")?;
    assert_eq!(fs::read(cover)?, b"a cover");
    assert_eq!(lock(&shelf).asked.len(), 3);
    Ok(())
}

#[test]
fn a_song_replaced_on_the_server_is_copied_from_its_beginning() -> TestResult {
    for version in [Some("Tuesday"), None] {
        let directory = tempfile::tempdir()?;
        let shelf = shelf(sound(7));
        {
            let mut shelf = lock(&shelf);
            shelf.is_slow = true;
            shelf.version = version.map(|_| "Monday".to_owned());
        }
        let account = account(&serve(&shelf)?)?;
        let downloads = open(directory.path(), &account)?;
        downloads.add(vec![song("one")]);
        wait(|| is_begun(&downloads, "one"));
        drop(downloads);
        let other = [sound(11), sound(3)].concat();
        {
            let mut shelf = lock(&shelf);
            shelf.song = Some(other.clone());
            shelf.version = version.map(str::to_owned);
            shelf.is_slow = false;
        }
        let downloads = open(directory.path(), &account)?;
        wait(|| is_done(&downloads, "one"));
        assert!(heard(&downloads, "one")? == other);
    }
    Ok(())
}

#[test]
fn an_album_has_its_cover_once_and_is_copied_in_its_order() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    let copies = downloads.copies();
    let ids = ["b", "a", "c"];
    downloads.add(ids.map(song).into());
    assert_eq!(copies.progress(ids), Some(Progress::Waiting));
    assert_eq!(copies.progress(["a", "other"]), None);
    assert_eq!(copies.progress([]), None);
    wait(|| copies.progress(ids) == Some(Progress::Done));
    let asked = lock(&shelf).asked.clone();
    let songs = asked.iter().filter(|it| it.ends_with("from 0"));
    let songs: Vec<_> = songs.collect();
    assert_eq!(songs, ["b from 0", "a from 0", "c from 0"]);
    let done = copies.songs(&account).into_iter().map(|song| song.id);
    assert_eq!(done.collect::<Vec<_>>(), ids);
    assert_eq!(kept(directory.path(), "covers").len(), 1);

    // It stays for the songs that are left.
    remove(&downloads, &["a", "b"]);
    wait(|| kept(directory.path(), "songs").len() == 1);
    assert!(copies.cover("cover-c").is_some_and(|cover| cover.exists()));
    assert_eq!(copies.progress(ids), None);
    remove(&downloads, &["c"]);
    wait(|| kept(directory.path(), "covers").is_empty());
    assert!(copies.songs(&account).is_empty());
    Ok(())
}

#[test]
fn what_was_asked_for_is_not_forgotten_when_the_application_ends() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).is_slow = true;
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    let ids = ["d", "c", "b", "a"];
    downloads.add(ids.map(song).into());
    wait(|| is_begun(&downloads, "d"));
    remove(&downloads, &["b"]);
    drop(downloads);
    lock(&shelf).is_slow = false;
    lock(&shelf).asked.clear();
    let downloads = open(directory.path(), &account)?;
    wait(|| is_done(&downloads, "a"));
    let asked = lock(&shelf).asked.clone();
    assert!(!asked[0].ends_with("from 0"), "{asked:?}");
    let songs = downloads
        .copies()
        .songs(&account)
        .into_iter()
        .map(|song| song.id);
    assert_eq!(songs.collect::<Vec<_>>(), ["d", "c", "a"]);
    assert_eq!(heard(&downloads, "d")?, sound(7));
    assert_eq!(kept(directory.path(), "songs").len(), 3);
    Ok(())
}

#[test]
fn a_song_removed_before_the_downloads_are_read_does_not_come_back() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    downloads.add(vec![song("one")]);
    wait(|| is_done(&downloads, "one"));
    downloads.be(Some(&account));
    downloads.add(vec![song("one")]);
    remove(&downloads, &["one"]);
    wait(|| kept(directory.path(), "songs").is_empty());
    assert_eq!(progress(&downloads, "one"), None);
    Ok(())
}

#[test]
fn a_song_asked_for_again_as_soon_as_it_is_cancelled_is_whole() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).is_slow = true;
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    for _ in 0..3 {
        downloads.add(vec![song("one")]);
        wait(|| is_begun(&downloads, "one"));
        remove(&downloads, &["one"]);
        downloads.add(vec![song("one")]);
        remove(&downloads, &["one"]);
    }
    downloads.add(vec![song("one")]);
    wait(|| is_done(&downloads, "one"));
    assert_eq!(heard(&downloads, "one")?, sound(7));
    assert!(downloads.copies().cover("cover-one").is_some());
    Ok(())
}

#[test]
fn names_that_lead_elsewhere_stay_in_the_directory() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let address = serve(&shelf)?;
    let account = account_of("../../Ada", &address)?;
    let downloads = open(&directory.path().join("songs"), &account)?;
    let strange = Song {
        cover: Some("../../cover".to_owned()),
        ..song("../../../one")
    };
    downloads.add(vec![strange.clone(), song("ONE"), song("one")]);
    let ids = [&*strange.id, "ONE", "one"];
    wait(|| downloads.copies().progress(ids) == Some(Progress::Done));
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    assert_eq!(kept(&directory.path().join("songs"), "songs").len(), 3);
    remove(&downloads, &["..", ""]);
    downloads.add(vec![song("after")]);
    wait(|| is_done(&downloads, "after"));
    assert!(is_done(&downloads, "one"));
    Ok(())
}

#[test]
fn each_listener_has_their_own_downloads() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let address = serve(&shelf)?;
    let (ada, bo) = (account(&address)?, account_of("Bo", &address)?);
    let downloads = open(directory.path(), &ada)?;
    let copies = downloads.copies();
    downloads.add(vec![song("one")]);
    wait(|| is_done(&downloads, "one"));
    let night = Listing {
        id: Some("night".to_owned()),
        title: Some("Night".to_owned()),
        songs: vec!["one".to_owned()],
    };
    copies.keep_playlists(&ada, vec![night.clone()]);
    downloads.be(Some(&bo));
    assert!(copies.of("one").is_none() && copies.songs(&ada).is_empty());
    downloads.add(vec![song("other")]);
    wait(|| is_done(&downloads, "other"));
    assert_eq!(copies.songs(&bo).len(), 1);
    downloads.be(None);
    assert!(copies.songs(&bo).is_empty() && copies.cover("cover-other").is_none());
    downloads.add(vec![song("third")]);
    assert_eq!(progress(&downloads, "third"), None);
    // Signed in again, with another token.
    downloads.be(Some(&account_of("ada", &address)?));
    wait(|| is_done(&downloads, "one"));
    assert_eq!(copies.songs(&ada).len(), 1);
    assert_eq!(copies.playlists(&ada), [night]);
    assert_eq!(copies.playlists(&bo), []);
    Ok(())
}

#[test]
fn songs_without_room_are_copied_once_another_is_removed() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).told_size = Some(1 << 60);
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    let ids = ["one", "two"];
    downloads.add(ids.map(song).into());
    let copies = downloads.copies();
    wait(|| copies.progress(ids) == Some(Progress::NoRoom));
    // The others are not tried.
    assert_eq!(progress(&downloads, "two"), Some(Progress::NoRoom));
    assert_eq!(lock(&shelf).asked, ["cover-one", "one from 0"]);
    lock(&shelf).told_size = None;
    remove(&downloads, &["other"]);
    wait(|| copies.progress(ids) == Some(Progress::Done));
    Ok(())
}

#[test]
fn a_song_that_the_server_has_no_more_does_not_hold_up_the_others() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).song = None;
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    downloads.add(vec![song("one")]);
    wait(|| progress(&downloads, "one") == Some(Progress::Gone));
    lock(&shelf).song = Some(sound(7));
    downloads.add(vec![song("two")]);
    wait(|| is_done(&downloads, "two"));
    assert_eq!(
        downloads.copies().progress(["one", "two"]),
        Some(Progress::Gone)
    );
    Ok(())
}

#[test]
fn a_page_in_place_of_the_server_is_not_kept() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).is_hidden = true;
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    downloads.add(vec![song("one")]);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(progress(&downloads, "one"), Some(Progress::Waiting));
    lock(&shelf).is_hidden = false;
    downloads.resume();
    wait(|| is_done(&downloads, "one"));
    let copy = downloads.copies().of("one").ok_or("the song is not here")?;
    assert!(copy.lyrics()?.is_some());
    assert!(downloads.copies().cover("cover-one").is_some());
    Ok(())
}

#[test]
fn an_account_that_is_refused_is_not_tried_again() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    lock(&shelf).is_closed = true;
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    downloads.add(vec![song("one"), song("two")]);
    wait(|| !lock(&shelf).asked.is_empty());
    for _ in 0..3 {
        thread::sleep(Duration::from_millis(100));
        downloads.resume();
        downloads.add(vec![song("three")]);
    }
    assert_eq!(lock(&shelf).asked, ["nothing"]);
    assert_eq!(progress(&downloads, "one"), Some(Progress::Refused));

    // The listener signs in again.
    lock(&shelf).is_closed = false;
    downloads.be(Some(&account));
    let ids = ["one", "two", "three"];
    wait(|| downloads.copies().progress(ids) == Some(Progress::Done));
    Ok(())
}

/// Follows the server of this listener, and what was copied from it. The records come
/// each time that they change.
fn follow(account: &Account, copies: &Copies) -> std::io::Result<(Sources, Receiver<Records>)> {
    let (tell, news) = mpsc::channel();
    let tell = Mutex::new(tell);
    let tell = move |told| {
        if let Told::Records { records, .. } = told {
            let tell = tell.lock().unwrap_or_else(PoisonError::into_inner);
            // The test may have ended.
            let _ = tell.send(*records);
        }
    };
    let sources = Sources::open(
        Place::Directories(Vec::new()),
        Some(account.clone()),
        vec![("one".to_owned(), true)],
        Vec::new(),
        Kept {
            copies: copies.clone(),
            covers: None,
        },
        PATIENCE,
        Arc::new(tell),
    )?;
    Ok((sources, news))
}

/// Waits for records with so many songs.
fn records_of(news: &Receiver<Records>, count: usize) -> Result<Records, RecvTimeoutError> {
    loop {
        let records = news.recv_timeout(PATIENCE)?;
        if records.all().len() == count {
            return Ok(records);
        }
    }
}

#[test]
fn without_the_server_there_is_what_was_copied() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let account = account(&serve(&shelf)?)?;
    let downloads = open(directory.path(), &account)?;
    downloads.add(vec![song("one"), song("two")]);
    wait(|| is_done(&downloads, "two"));
    let copies = downloads.copies();
    let listing = |title: &str, songs: &[&str]| Listing {
        id: Some(title.to_owned()),
        title: Some(title.to_owned()),
        songs: songs.iter().map(|&song| song.to_owned()).collect(),
    };
    let night = listing("Night", &["gone", "two", "one"]);
    copies.keep_playlists(&account, vec![night, listing("Day", &["gone"])]);
    drop(downloads);

    // Another run of the application.
    lock(&shelf).is_hidden = true;
    let downloads = open(directory.path(), &account)?;
    wait(|| is_done(&downloads, "two"));
    let (sources, news) = follow(&account, downloads.copies())?;
    let records = records_of(&news, 2)?;
    let playlists = records.playlists().iter();
    let playlists: Vec<_> = playlists
        .map(|it| (it.title.as_deref(), it.tracks.len()))
        .collect();
    // The server is still to be told that the first is in the list.
    assert_eq!(playlists, [(None, 1), (Some("Night"), 2)]);
    let track = records.find("one").ok_or("the song is not here")?;
    assert!(track.server().is_some());
    assert_eq!(fs::read(track.address())?, sound(7));
    assert_eq!(track.cover(300)?.as_deref(), Some(&b"a cover"[..]));
    assert!(track.lyrics()?.is_some());

    remove(&downloads, &["two"]);
    sources.follow_copies();
    let after = records_of(&news, 1)?;
    assert_eq!(after.find("one"), Some(track));
    remove(&downloads, &["one"]);
    assert!(track.address().starts_with("http"));
    Ok(())
}

/// The application, whose listener is signed in, on the page of the only album.
fn at_the_album(
    directory: &Path,
    account: &Account,
) -> Result<(Stage, Receiver<News>), Box<dyn std::error::Error>> {
    let (kept_in, downloaded_in) = (directory.join("kept"), directory.join("downloads"));
    fs::create_dir_all(&kept_in)?;
    fs::write(kept_in.join("server.json"), serde_json::to_vec(account)?)?;
    let (tell, news) = mpsc::channel();
    let tell = Mutex::new(tell);
    let tell = move |told| {
        let tell = tell.lock().unwrap_or_else(PoisonError::into_inner);
        // The test may have ended.
        let _ = tell.send(told);
    };
    let mut stage = Stage::default();
    let nowhere = Place::Directories(Vec::new());
    stage.start(nowhere, kept_in, downloaded_in, "en", Arc::new(tell))?;
    until(&mut stage, &news, |stage| !stage.awaits_server())?;
    touch(&mut stage, Target::Entry(Entry::Page(Section::Albums)));
    touch(&mut stage, Target::Cell(0));
    Ok((stage, news))
}

fn until(
    stage: &mut Stage,
    news: &Receiver<News>,
    is_there: impl Fn(&Stage) -> bool,
) -> Result<(), RecvTimeoutError> {
    while !is_there(stage) {
        stage.learn(news.recv_timeout(PATIENCE)?);
    }
    Ok(())
}

fn touch(stage: &mut Stage, target: Target) {
    stage.touch(stage::Target::Browsing(target), Button::Confirm);
}

/// Among the options that are open.
fn choose(stage: &mut Stage, deed: Deed) -> TestResult {
    let options = stage.browsing.options().ok_or("no options")?;
    let mut choices = options.choices().iter();
    let place = choices.position(|choice| *choice == Choice::Download(deed));
    touch(stage, Target::Choice(place.ok_or("no such option")?));
    Ok(())
}

/// Those that the options that are open have.
fn deeds(stage: &Stage) -> Vec<Deed> {
    let options = stage.browsing.options();
    let choices = options.map_or(&[][..], |options| options.choices());
    let deeds = choices.iter().filter_map(|choice| match choice {
        Choice::Download(deed) => Some(*deed),
        _ => None,
    });
    deeds.collect()
}

const ALBUM: Of = Of::Album(0);
const BUTTON: Target = Target::Spot(Spot::Action(Action::Download));

fn is_all_done(stage: &Stage) -> bool {
    stage.browsing.progress_of(ALBUM) == Some(Progress::Done)
}

fn has_row(stage: &Stage) -> bool {
    let mut rows = stage.browsing.rows().iter();
    rows.any(|row| row.about == About::Downloaded)
}

#[test]
fn an_album_is_copied_then_removed_once_the_listener_is_sure() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let account = account(&serve(&shelf)?)?;
    let (mut stage, news) = at_the_album(directory.path(), &account)?;
    assert_eq!(stage.browsing.progress_of(ALBUM), None);
    touch(&mut stage, BUTTON);
    // The button tells it.
    assert_eq!(stage.take_notice(), None);
    until(&mut stage, &news, is_all_done)?;
    assert!(has_row(&stage));

    touch(&mut stage, BUTTON);
    assert_eq!(stage.question(), Some((Question::Removal, false)));
    assert_eq!(stage.removed(), 2);
    stage.press(Button::Confirm);
    assert!(stage.question().is_none() && is_all_done(&stage));
    touch(&mut stage, BUTTON);
    stage.press(Button::Right);
    stage.press(Button::Confirm);
    assert_eq!(stage.browsing.progress_of(ALBUM), None);
    assert!(!has_row(&stage));
    Ok(())
}

#[test]
fn a_download_is_given_up_from_the_options_and_keeps_what_is_whole() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(sound(7));
    let account = account(&serve(&shelf)?)?;
    let (mut stage, news) = at_the_album(directory.path(), &account)?;
    stage.touch(
        stage::Target::Browsing(Target::Spot(Spot::Song(0))),
        Button::Menu,
    );
    choose(&mut stage, Deed::Start)?;
    assert_eq!(stage.take_notice(), Some(Notice::DownloadStarted));
    until(&mut stage, &news, |stage| {
        stage.browsing.is_downloaded("one")
    })?;
    assert_eq!(stage.browsing.progress_of(ALBUM), None);

    lock(&shelf).song = None;
    touch(&mut stage, BUTTON);
    until(&mut stage, &news, |stage| {
        stage.browsing.progress_of(ALBUM) == Some(Progress::Gone)
    })?;
    stage.press(Button::Menu);
    assert_eq!(deeds(&stage), [Deed::Cancel, Deed::Remove]);
    choose(&mut stage, Deed::Cancel)?;
    assert_eq!(stage.browsing.progress_of(ALBUM), None);
    assert!(stage.browsing.is_downloaded("one"));

    // What is here can go too.
    stage.press(Button::Menu);
    assert_eq!(deeds(&stage), [Deed::Start, Deed::Remove]);
    choose(&mut stage, Deed::Remove)?;
    assert_eq!(stage.question(), Some((Question::Removal, false)));
    assert_eq!(stage.removed(), 1);
    stage.press(Button::Right);
    stage.press(Button::Confirm);
    assert!(!stage.browsing.is_downloaded("one") && !has_row(&stage));
    stage.press(Button::Menu);
    assert_eq!(deeds(&stage), [Deed::Start]);
    Ok(())
}
