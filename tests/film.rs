//! Plays films that the `ffmpeg` command generates, drawn with libmpv's
//! software renderer in place of the window.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, c_int, c_void};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use hearth_cinema::drive::{self, Contents, Written};
use hearth_cinema::film::{Film, Report};
use hearth_cinema::language::Language;
use hearth_cinema::playback::Order;
use hearth_cinema::tracks::{Purpose, SubtitlesFile};
use libmpv2_sys::{
    MPV_RENDER_API_TYPE_SW, mpv_format_MPV_FORMAT_INT64 as NUMBER, mpv_get_property, mpv_handle,
    mpv_render_context, mpv_render_context_create, mpv_render_context_free,
    mpv_render_context_render, mpv_render_param,
    mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE as API_TYPE,
    mpv_render_param_type_MPV_RENDER_PARAM_INVALID as END,
    mpv_render_param_type_MPV_RENDER_PARAM_SW_FORMAT as FORMAT,
    mpv_render_param_type_MPV_RENDER_PARAM_SW_POINTER as POINTER,
    mpv_render_param_type_MPV_RENDER_PARAM_SW_SIZE as SIZE,
    mpv_render_param_type_MPV_RENDER_PARAM_SW_STRIDE as STRIDE, mpv_set_property_string,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LENGTH: f64 = 20.0;

/// Draws a film, as small as can be, until it is dropped.
struct Screen(*mut mpv_render_context);

impl Screen {
    fn of(client: *mut mpv_handle) -> Self {
        let mut context = null_mut();
        let mut params = [
            param(API_TYPE, MPV_RENDER_API_TYPE_SW.as_ptr().cast_mut().cast()),
            param(END, null_mut()),
        ];
        // SAFETY: the client is alive, and the parameters end with END.
        let status =
            unsafe { mpv_render_context_create(&mut context, client, params.as_mut_ptr()) };
        assert_eq!(status, 0);
        Self(context)
    }

    fn draw(&self) {
        let mut size: [c_int; 2] = [16, 16];
        let mut stride: usize = 64;
        let mut pixels = [0_u32; 16 * 16];
        let mut params = [
            param(SIZE, size.as_mut_ptr().cast()),
            param(FORMAT, c"rgb0".as_ptr().cast_mut().cast()),
            param(STRIDE, (&raw mut stride).cast()),
            param(POINTER, pixels.as_mut_ptr().cast()),
            param(END, null_mut()),
        ];
        // SAFETY: the context is alive, and `pixels` holds 16 rows of `stride`
        // bytes.
        let status = unsafe { mpv_render_context_render(self.0, params.as_mut_ptr()) };
        assert_eq!(status, 0);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: created by `of`, and freed once.
        unsafe { mpv_render_context_free(self.0) };
    }
}

fn param(kind: u32, data: *mut c_void) -> mpv_render_param {
    mpv_render_param { type_: kind, data }
}

/// A film that plays; the screen goes before it, as the window does.
struct Playing {
    screen: Screen,
    film: Film,
    reports: Receiver<Report>,
}

impl Playing {
    fn open(path: &Path, position: f64) -> Result<Self, Box<dyn std::error::Error>> {
        Self::start(Film::new()?, path, position)
    }

    fn start(
        mut film: Film,
        path: &Path,
        position: f64,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let screen = Screen::of(film.client());
        let (sender, reports) = mpsc::channel();
        film.follow(move |report| {
            let _ = sender.send(report);
        })?;
        film.open(path.to_str().ok_or("path")?, &[], position, false)?;
        film.obey(Order::Play)?;
        Ok(Self {
            screen,
            film,
            reports,
        })
    }

    /// The track that libmpv has in this place, by its number.
    fn track(&self, place: &CStr) -> Option<i64> {
        let mut track = 0_i64;
        // SAFETY: the client is alive, and `track` holds what the format asks.
        let status = unsafe {
            mpv_get_property(
                self.film.client(),
                place.as_ptr(),
                NUMBER,
                (&raw mut track).cast(),
            )
        };
        (status == 0).then_some(track)
    }

    /// Plays until a report is what is expected, and returns those before it.
    fn play_until(&self, expected: impl Fn(&Report) -> bool) -> Vec<Report> {
        let start = Instant::now();
        let mut reports = Vec::new();
        while start.elapsed() < Duration::from_secs(20) {
            self.screen.draw();
            for report in self.reports.try_iter() {
                if expected(&report) {
                    return reports;
                }
                reports.push(report);
            }
        }
        panic!("not reported: {reports:?}");
    }
}

fn generate(film: &Path, options: &[&str]) -> std::io::Result<()> {
    let status = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-f", "lavfi", "-i"])
        .arg(format!("testsrc=size=320x180:rate=24:duration={LENGTH}"))
        .args(options)
        .args(["-c:v", "mpeg4", "-g", "24"])
        .arg(film)
        .status()?;
    assert!(status.success());
    Ok(())
}

fn is_after(position: f64) -> impl Fn(&Report) -> bool {
    move |report| matches!(report, Report::Reached(at) if *at >= position)
}

#[test]
fn a_film_goes_where_it_is_sent_and_tells_its_end() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    generate(&path, &["-metadata", "title=A film"])?;
    let written = Written {
        title: Some("A film".to_owned()),
        length: Some(LENGTH),
        has_cover: false,
    };
    assert_eq!(drive::read(&path)?, Contents::Video(written));

    let playing = Playing::open(&path, 0.0)?;

    let opened = |report: &Report| matches!(report, Report::Opened(film) if film.title == "A film" && film.seekable);
    // The length can be known first.
    let length = Report::Lasts(LENGTH);
    if !playing.play_until(opened).contains(&length) {
        playing.play_until(|report| *report == length);
    }
    playing.play_until(is_after(0.1));

    playing.film.obey(Order::Seek(18.0))?;
    playing.play_until(|report| *report == Report::Arrived);
    let before = playing.play_until(is_after(18.5));
    assert!(!before.contains(&Report::Ended));
    playing.play_until(|report| *report == Report::Ended);
    Ok(())
}

#[test]
fn a_film_waits_for_its_voices_and_subtitles() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    let text = directory.path().join("text.srt");
    fs::write(&text, "1\n00:00:01,000 --> 00:00:19,000\nA sentence\n")?;
    let text = text.to_str().ok_or("path")?;
    generate(
        &path,
        &[
            &["-f", "lavfi", "-i", "sine=duration=20", "-i", text][..],
            &["-map", "0", "-map", "1", "-map", "1", "-map", "2"],
            &["-c:a", "aac", "-c:s", "srt", "-ac:a:1", "2"],
            &["-metadata:s:a:0", "language=fre"],
            &["-metadata:s:a:0", "title=Commentaire"],
            &[
                "-metadata:s:a:1",
                "language=jpn",
                "-disposition:a:1",
                "default",
            ],
            &[
                "-metadata:s:s:0",
                "language=ger",
                "-disposition:s:0",
                "forced",
            ],
        ]
        .concat(),
    )?;
    let lost = SubtitlesFile {
        location: "/nowhere.srt".to_owned(),
        language: None,
        title: String::new(),
        purpose: Purpose::Everyone,
        is_forced: false,
    };
    let given = SubtitlesFile {
        location: text.to_owned(),
        ..lost.clone()
    };

    let mut film = Film::new()?;
    let screen = Screen::of(film.client());
    let (sender, reports) = mpsc::channel();
    film.follow(move |report| {
        let _ = sender.send(report);
    })?;
    film.open(path.to_str().ok_or("path")?, &[lost, given], 0.0, false)?;
    let playing = Playing {
        screen,
        film,
        reports,
    };
    let opened = RefCell::new(None);
    playing.play_until(|report| {
        if let Report::Opened(film) = report {
            *opened.borrow_mut() = Some(film.clone());
        }
        matches!(report, Report::Opened(_))
    });
    let film = opened.into_inner().ok_or("not opened")?;

    let voices: Vec<_> = film
        .voices
        .iter()
        .map(|track| {
            (
                track.language.clone(),
                track.purpose,
                track.channels,
                track.is_default,
            )
        })
        .collect();
    let language = |code| Language::read(code);
    assert_eq!(
        voices,
        [
            (language("fr"), Purpose::Commentary, 1, false),
            (language("ja"), Purpose::Everyone, 2, true),
        ]
    );
    let subtitles: Vec<_> = film
        .subtitles
        .iter()
        .map(|track| {
            (
                track.language.clone(),
                track.is_forced,
                track.file.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        subtitles,
        [(language("de"), true, None), (None, false, Some(text))]
    );

    for clear in [true, false] {
        let voice = film.voices[1].id;
        playing.film.obey(Order::Speak { voice, clear })?;
    }
    let (first, other) = (film.subtitles[0].id, film.subtitles[1].id);
    for (shown, second) in [
        (Some(first), Some(other)),
        // They change places.
        (Some(other), Some(first)),
        (Some(other), None),
        (None, None),
    ] {
        playing.film.obey(Order::Subtitles { shown, second })?;
        assert_eq!(playing.track(c"sid"), shown);
        assert_eq!(playing.track(c"secondary-sid"), second);
    }
    playing.film.obey(Order::Play)?;
    playing.play_until(is_after(0.5));
    Ok(())
}

#[test]
fn the_name_of_a_film_does_not_describe_the_subtitles_beside_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("Forced March.mkv");
    generate(&path, &[])?;
    let text = "1\n00:00:01,000 --> 00:00:19,000\nA sentence\n";
    fs::write(path.with_extension("en.srt"), text)?;
    let playing = Playing::open(&path, 0.0)?;
    playing.play_until(|report| {
        let Report::Opened(film) = report else {
            return false;
        };
        let [track] = &film.subtitles[..] else {
            return false;
        };
        track.language == Language::read("en") && !track.is_forced && track.title.is_empty()
    });
    Ok(())
}

#[test]
fn a_film_starts_from_the_place_kept() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    generate(&path, &[])?;
    let playing = Playing::open(&path, 12.3)?;
    let before = playing.play_until(is_after(12.3));
    assert!(
        !before
            .iter()
            .any(|report| matches!(report, Report::Reached(_))),
        "{before:?}"
    );
    Ok(())
}

#[test]
fn a_film_recorded_without_its_length_plays() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("A.film.1080p.mkv");
    // Written to a pipe, the file cannot be completed with its length.
    let recorded = directory.path().join("recorded.mkv");
    generate(&recorded, &[])?;
    let copy = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-i"])
        .arg(&recorded)
        .args(["-c", "copy", "-f", "matroska", "pipe:1"])
        .output()?;
    fs::write(&path, copy.stdout)?;

    let playing = Playing::open(&path, 0.0)?;
    playing.play_until(|report| matches!(report, Report::Opened(film) if film.title == "A film"));
    playing.play_until(is_after(0.5));
    playing.film.obey(Order::Seek(10.0))?;
    playing.play_until(|report| *report == Report::Arrived);
    playing.play_until(is_after(10.0));
    Ok(())
}

#[test]
fn a_film_with_a_sound_ends_without_a_speaker() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    generate(&path, &["-f", "lavfi", "-i", "sine=duration=20"])?;
    let film = Film::new()?;
    // Nothing can be written there.
    for (name, value) in [(c"ao", c"pcm"), (c"ao-pcm-file", c"/dev/null/sound")] {
        // SAFETY: the client is alive, and both strings end with a zero.
        let status =
            unsafe { mpv_set_property_string(film.client(), name.as_ptr(), value.as_ptr()) };
        assert_eq!(status, 0);
    }
    let playing = Playing::start(film, &path, 19.0)?;
    let before = playing.play_until(|report| *report == Report::Ended);
    assert!(before.contains(&Report::Arrived), "{before:?}");
    assert!(!before.contains(&Report::Failed), "{before:?}");
    Ok(())
}

#[test]
fn a_film_without_a_picture_never_arrives() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    generate(&path, &[])?;
    // What follows the header is lost.
    let whole = std::fs::read(&path)?;
    let cluster = [0x1F, 0x43, 0xB6, 0x75];
    let header = whole.windows(4).position(|bytes| bytes == cluster);
    fs::write(&path, &whole[..header.ok_or("no cluster")?])?;

    let playing = Playing::open(&path, 0.0)?;
    let before = playing.play_until(|report| matches!(report, Report::Failed | Report::Ended));
    assert!(
        before
            .iter()
            .any(|report| matches!(report, Report::Opened(_)))
    );
    assert!(!before.contains(&Report::Arrived), "{before:?}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_film_that_streams_tells_that_it_cannot_be_searched() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    assert!(Command::new("mkfifo").arg(&path).status()?.success());
    let pipe = path.clone();
    let stream = thread::spawn(move || generate(&pipe, &["-y", "-f", "matroska"]));

    let playing = Playing::open(&path, 0.0)?;
    playing.play_until(|report| matches!(report, Report::Opened(film) if !film.seekable));
    playing.play_until(is_after(0.5));
    playing.film.obey(Order::Leave)?;
    drop(playing);
    // Its reader is gone, or it had written all.
    drop(stream.join());
    Ok(())
}

/// Gives a film from where it is asked, but hangs up at `hole` unless that is
/// after it.
fn give(mut stream: TcpStream, film: &[u8], hole: Option<usize>) -> std::io::Result<()> {
    let mut start = 0;
    for line in BufReader::new(stream.try_clone()?).lines() {
        let line = line?.to_lowercase();
        if let Some(range) = line.strip_prefix("range: bytes=") {
            start = range.split('-').next().unwrap_or("0").parse().unwrap_or(0);
        }
        if line.is_empty() {
            break;
        }
    }
    let size = film.len();
    let (end, left) = (size - 1, size - start);
    write!(
        stream,
        "HTTP/1.1 206 \r\nContent-Range: bytes {start}-{end}/{size}\r\n\
         Content-Length: {left}\r\nConnection: close\r\n\r\n"
    )?;
    let until = hole.filter(|hole| start <= *hole).unwrap_or(size);
    stream.write_all(&film[start..until])
}

#[test]
fn a_film_stands_still_while_its_server_is_away_and_goes_on() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    generate(&path, &[])?;
    let film = fs::read(&path)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}/film", listener.local_addr()?);
    let is_back = Arc::new(AtomicBool::new(false));
    let back = Arc::clone(&is_back);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let hole = (!is_back.load(Ordering::Relaxed)).then_some(film.len() / 2);
            // libmpv leaves early to read another part.
            let _ = give(stream, &film, hole);
        }
    });

    let playing = Playing::open(Path::new(&address), 8.0)?;
    playing.play_until(|report| *report == Report::Starved(true));
    back.store(true, Ordering::Relaxed);
    playing.play_until(|report| *report == Report::Starved(false));
    let before = playing.play_until(|report| *report == Report::Ended);
    let last = before.iter().rev().find_map(|report| match report {
        Report::Reached(position) => Some(*position),
        _ => None,
    });
    assert!(last.is_some_and(|last| last > LENGTH - 1.0), "{before:?}");
    Ok(())
}

#[test]
fn a_file_that_is_not_a_film_fails() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    fs::write(&path, "not a film")?;
    let playing = Playing::open(&path, 0.0)?;
    playing.play_until(|report| *report == Report::Failed);
    Ok(())
}

#[test]
fn a_file_leads_to_no_address() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("film.mkv");
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let address = format!("http://{}/film.mkv", listener.local_addr()?);
    for list in [
        format!("#EXTM3U\n{address}\n"),
        format!("#EXTM3U\n#EXT-X-TARGETDURATION:9\n#EXTINF:9,\n{address}\n#EXT-X-ENDLIST\n"),
    ] {
        fs::write(&path, list)?;
        let playing = Playing::open(&path, 0.0)?;
        playing.play_until(|report| *report == Report::Failed);
        assert!(listener.accept().is_err(), "the address was asked for");
    }
    Ok(())
}
