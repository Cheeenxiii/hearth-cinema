//! Copies films from a server that gives them as Jellyfin does, and that goes
//! away in the middle.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use hearth_cinema::account::Account;
use hearth_cinema::downloads::{Downloads, Progress};
use hearth_cinema::jellyfin::Server;
use hearth_cinema::library::{Episode, EpisodeVideo, Kind, Library, Pictures, Title, Watched};
use hearth_cinema::pictures;
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PATIENCE: Duration = Duration::from_secs(20);

/// What the server does, which a test may change at any time.
#[derive(Default)]
struct Shelf {
    /// `None` when it has the film no more.
    film: Option<Vec<u8>>,
    /// Changes with the film.
    version: String,
    /// It hangs up after this many bytes of the film, once.
    cut_after: Option<usize>,
    /// It gives the film slowly enough to be stopped.
    is_slow: bool,
    /// Where the film was asked from.
    asked: Vec<usize>,
}

type SharedShelf = Arc<Mutex<Shelf>>;

fn lock(shelf: &SharedShelf) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(shelf: &SharedShelf) -> std::io::Result<Server> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}", listener.local_addr()?);
    let shelf = Arc::clone(shelf);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // A client that leaves early fails its own test.
            let _ = reply(stream, &shelf);
        }
    });
    Ok(Server::new(&address, "device"))
}

fn reply(mut stream: TcpStream, shelf: &SharedShelf) -> std::io::Result<()> {
    let (mut path, mut from, mut version) = (String::new(), 0, None);
    for line in BufReader::new(stream.try_clone()?).lines() {
        let line = line?;
        let Some((name, value)) = line.split_once(": ") else {
            if line.is_empty() {
                break;
            }
            path = line.split([' ', '?']).nth(1).unwrap_or_default().to_owned();
            continue;
        };
        match name.to_ascii_lowercase().as_str() {
            "range" => {
                let start = value.trim_start_matches("bytes=").split('-').next();
                from = start.and_then(|it| it.parse().ok()).unwrap_or_default();
            }
            "if-range" => version = Some(value.to_owned()),
            _ => {}
        }
    }
    if path == "/Videos/film/stream" || path == "/Videos/one/stream" {
        return give_film(&mut stream, shelf, from, version);
    }
    let content = match path.as_str() {
        "/Items/film" | "/Items/one" => json!({ "Id": "film", "Type": "Movie", "MediaStreams": [{
            "Type": "Subtitle", "Index": 3, "Codec": "subrip", "Language": "fre",
            "IsExternal": true, "IsTextSubtitleStream": true,
        }] })
        .to_string(),
        "/MediaSegments/film" => {
            json!({ "Items": [{ "Type": "Outro", "StartTicks": 100, "EndTicks": 200 }] })
                .to_string()
        }
        "/Videos/film/film/Subtitles/3/Stream.srt" => "subtitles".to_owned(),
        "/Items/film/Images/Primary" => "poster".to_owned(),
        _ => return write!(stream, "HTTP/1.1 500 \r\nContent-Length: 0\r\n\r\n"),
    };
    let length = content.len();
    write!(
        stream,
        "HTTP/1.1 200 \r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{content}"
    )
}

fn give_film(
    stream: &mut TcpStream,
    shelf: &SharedShelf,
    from: usize,
    asked: Option<String>,
) -> std::io::Result<()> {
    let (film, version, cut_after, is_slow) = {
        let mut shelf = lock(shelf);
        shelf.asked.push(from);
        let cut_after = shelf.cut_after.take();
        (
            shelf.film.clone(),
            shelf.version.clone(),
            cut_after,
            shelf.is_slow,
        )
    };
    let Some(film) = film else {
        return write!(stream, "HTTP/1.1 404 \r\nContent-Length: 0\r\n\r\n");
    };
    let size = film.len();
    let is_same = asked.is_none_or(|asked| asked == version);
    let from = if is_same { from } else { 0 };
    if is_same {
        write!(
            stream,
            "HTTP/1.1 206 \r\nContent-Range: bytes {from}-{}/{size}\r\n",
            size - 1
        )?;
    } else {
        write!(stream, "HTTP/1.1 200 \r\n")?;
    }
    let length = size - from;
    write!(
        stream,
        "Last-Modified: {version}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    )?;
    let until = cut_after.map_or(size, |cut| size.min(from + cut));
    for part in film[from..until].chunks(64 << 10) {
        stream.write_all(part)?;
        if is_slow {
            thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(())
}

fn film(seed: usize) -> Vec<u8> {
    (0..3_000_000).map(|at| ((at * seed) >> 7) as u8).collect()
}

fn shelf(film: Vec<u8>) -> SharedShelf {
    Arc::new(Mutex::new(Shelf {
        film: Some(film),
        version: "Monday".to_owned(),
        ..Shelf::default()
    }))
}

fn title(id: &str, kind: Kind) -> Title {
    Title {
        id: id.to_owned(),
        kind,
        name: "A title".to_owned(),
        year: None,
        synopsis: String::new(),
        genres: Vec::new(),
        length: None,
        added: None,
        watched: Watched::Never,
        pictures: Pictures {
            poster: Some("1f".to_owned()),
            ..Pictures::default()
        },
        original_language: None,
        is_listed: false,
        on_drive: false,
        is_downloaded: false,
    }
}

fn account(server: &Server) -> serde_json::Result<Account> {
    let session = serde_json::from_value(json!({ "viewer": "sam", "token": "secret" }))?;
    Ok(Account::new(server, session))
}

fn open(directory: &Path, server: &Server) -> Result<Downloads, Box<dyn std::error::Error>> {
    let downloads = Downloads::new(directory.to_owned(), || {})?;
    downloads.be(Some(account(server)?));
    Ok(downloads)
}

fn wait(is_there: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_there() {
        assert!(start.elapsed() < PATIENCE, "nothing comes");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_film_goes_on_where_it_was_cut_and_plays_without_the_server() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).cut_after = Some(1_000_000);
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    assert_eq!(lock(&shelf).asked, [0, 1_000_000]);
    drop(downloads);

    // Another run of the application, without the server.
    let downloads = open(
        directory.path(),
        &Server::new("http://127.0.0.1:9", "device"),
    )?;
    wait(|| !downloads.is_empty());
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert_eq!(fs::read(&local.file)?, film(7));
    assert_eq!(local.course.credits, Some(1e-5));
    assert_eq!(local.subtitles.len(), 1);
    assert_eq!(fs::read(&local.subtitles[0].location)?, b"subtitles");
    let gallery = downloads.gallery();
    let poster = &gallery[&(pictures::Kind::Poster, "film".to_owned())];
    assert_eq!(poster.read(300)?, b"poster");
    let library = downloads.library(&Library::default());
    assert_eq!(library.titles.len(), 1);
    assert!(library.titles[0].is_downloaded);
    Ok(())
}

#[test]
fn a_film_replaced_on_the_server_is_copied_from_its_beginning() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(part)) if part > 0.2));
    downloads.hold(true);
    wait(|| downloads.progress("film") == Some(Progress::Waiting));
    {
        let mut shelf = lock(&shelf);
        shelf.film = Some(film(11));
        shelf.version = "Tuesday".to_owned();
        shelf.is_slow = false;
    }
    downloads.hold(false);
    wait(|| downloads.progress("film") == Some(Progress::Done));
    let local = downloads.local("film").ok_or("the film is not here")?;
    assert_eq!(fs::read(&local.file)?, film(11));
    Ok(())
}

#[test]
fn nothing_is_left_of_a_film_removed_while_it_is_copied() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).is_slow = true;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| matches!(downloads.progress("film"), Some(Progress::Copying(_))));
    let kept = directory.path().join("sam/film");
    assert!(kept.exists());
    downloads.remove("film");
    assert_eq!(downloads.progress("film"), None);
    wait(|| !kept.exists());
    Ok(())
}

#[test]
fn a_film_that_the_server_has_no_more_does_not_hold_up_the_others() -> TestResult {
    let directory = tempfile::tempdir()?;
    let shelf = shelf(film(7));
    lock(&shelf).film = None;
    let server = serve(&shelf)?;
    let downloads = open(directory.path(), &server)?;
    downloads.add(title("film", Kind::Film), "film".to_owned(), None);
    wait(|| downloads.progress("film") == Some(Progress::Gone));
    lock(&shelf).film = Some(film(7));
    let episode = EpisodeVideo {
        video: "one".to_owned(),
        episode: Episode {
            name: String::new(),
            season: Some(1),
            number: Some(1),
            still: None,
        },
        synopsis: String::new(),
        length: None,
        position: 0.0,
        watched: false,
    };
    let series = title("series", Kind::Series);
    downloads.add(series, "one".to_owned(), Some(episode.clone()));
    wait(|| downloads.progress("one") == Some(Progress::Done));
    let library = downloads.library(&Library::default());
    assert_eq!(library.titles.len(), 1);
    assert_eq!(library.episodes("series"), [episode]);
    Ok(())
}
