//! Makes the thumbnails of a film that the `ffmpeg` command generates.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use hearth_cinema::thumbnails::{Thumbnails, count};

const LENGTH: f64 = 35.0;

fn generate(film: &Path, options: &[&str]) -> std::io::Result<()> {
    let status = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-f", "lavfi", "-i"])
        .arg(format!("testsrc=size=640x360:rate=24:duration={LENGTH}"))
        .args(["-c:v", "mpeg4", "-g", "48"])
        .args(options)
        .arg(film)
        .status()?;
    assert!(status.success());
    Ok(())
}

fn thumbnails_of(name: &str, options: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let film = directory.path().join(name);
    generate(&film, options)?;

    let thumbnails = Arc::new(Thumbnails::default());
    let (made, reports) = mpsc::channel();
    thumbnails.make(film, LENGTH, move |index| {
        let _ = made.send(index);
    })?;
    let mut pictures = Vec::new();
    for _ in 0..count(LENGTH) {
        let index = reports.recv_timeout(Duration::from_secs(20))?;
        pictures.push(thumbnails.get(index).ok_or("no picture")?);
    }

    assert_eq!(pictures.len(), 4);
    for picture in &pictures {
        assert!(picture.starts_with(&[0xff, 0xd8]), "not a JPEG file");
    }
    // The test picture shows the time: each is taken at its own.
    assert!(pictures.windows(2).all(|pair| pair[0] != pair[1]));
    Ok(())
}

#[test]
fn every_thumbnail_of_a_film_is_made() -> Result<(), Box<dyn std::error::Error>> {
    thumbnails_of("film.mkv", &[])
}

#[test]
fn a_recording_that_does_not_start_at_zero_has_the_same_thumbnails()
-> Result<(), Box<dyn std::error::Error>> {
    thumbnails_of("recording.ts", &["-output_ts_offset", "1000"])
}
