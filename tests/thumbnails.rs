//! Makes the thumbnails of films that the `ffmpeg` command generates.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use hearth_cinema::thumbnails::{Event, Thumbnails, count, of_file};

type Error = Box<dyn std::error::Error>;

const LENGTH: f64 = 35.0;

fn ffmpeg(arguments: &[&str], film: &Path) -> std::io::Result<()> {
    let status = Command::new("ffmpeg")
        .args(["-loglevel", "error"])
        .args(arguments)
        .arg(film)
        .status()?;
    assert!(status.success());
    Ok(())
}

/// A film whose picture shows the time and starts `delay` seconds after its
/// sound, with keyframes away from where the thumbnails are.
fn generate(film: &Path, codec: &str, delay: &str) -> std::io::Result<()> {
    let sound = format!("sine=duration={LENGTH}");
    let picture = format!("testsrc=size=640x360:rate=24:duration={LENGTH}");
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            &sound,
            "-itsoffset",
            delay,
            "-f",
            "lavfi",
            "-i",
            &picture,
            "-map",
            "0",
            "-map",
            "1",
            "-c:a",
            "mp2",
            "-c:v",
            codec,
            "-pix_fmt",
            "yuv420p",
            "-g",
            "53",
        ],
        film,
    )
}

fn thumbnails_of(film: &Path) -> Result<Vec<Arc<[u8]>>, Error> {
    let thumbnails = Arc::new(Thumbnails::default());
    let (made, reports) = mpsc::channel();
    thumbnails.make(of_file(film.into()), LENGTH, move |event| {
        let _ = made.send(event);
    })?;
    assert_eq!(
        reports.recv_timeout(Duration::from_secs(20))?,
        Event::Opened
    );
    for _ in 0..count(LENGTH) {
        reports.recv_timeout(Duration::from_secs(20))?;
    }
    (0..count(LENGTH))
        .map(|index| Ok(thumbnails.get(index).ok_or("no picture")?.jpeg))
        .collect()
}

#[test]
fn every_thumbnail_of_a_film_is_made() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let film = directory.path().join("film.mkv");
    generate(&film, "mpeg4", "0")?;

    let pictures = thumbnails_of(&film)?;
    assert_eq!(pictures.len(), 4);
    for picture in &pictures {
        assert!(picture.starts_with(&[0xff, 0xd8]), "not a JPEG file");
    }
    // Each is taken at its own time.
    assert!(pictures.windows(2).all(|pair| pair[0] != pair[1]));
    Ok(())
}

/// A recording has no index, and seldom starts at zero.
#[test]
fn a_recording_has_the_same_thumbnails_as_the_film() -> Result<(), Error> {
    for (codec, delay) in [("mpeg2video", "0.7"), ("libx264", "0"), ("libx264", "0.7")] {
        let directory = tempfile::tempdir()?;
        let film = directory.path().join("film.mkv");
        let recording = directory.path().join("recording.ts");
        generate(&film, codec, delay)?;
        let source = film.to_str().ok_or("path")?;
        ffmpeg(
            &["-i", source, "-c", "copy", "-output_ts_offset", "1000"],
            &recording,
        )?;
        for (index, pair) in thumbnails_of(&film)?
            .iter()
            .zip(thumbnails_of(&recording)?)
            .enumerate()
        {
            assert!(
                *pair.0 == pair.1,
                "{codec}, {delay} s late: thumbnail {index} differs"
            );
        }
    }
    Ok(())
}
