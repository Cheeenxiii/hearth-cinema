//! Reads the music of a drive, in the formats that people have.

mod common;

use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

use common::make;
use hearth_music::drive::{self, Found};
use hearth_music::library::{Library, Song};

const TONE: &str = "-f lavfi -i sine=d=1";
const TONE_AND_COVER: &str = "-f lavfi -i sine=d=1 -f lavfi -i color=red:s=64x64:d=1:r=1 \
     -map 0 -map 1 -frames:v 1 -c:v mjpeg -disposition:v attached_pic";

fn tag(path: &Path, tags: &[(&str, &str)]) -> io::Result<()> {
    make_with(TONE, path, tags)
}

fn make_with(arguments: &str, path: &Path, tags: &[(&str, &str)]) -> io::Result<()> {
    let mut more = Vec::new();
    for (name, value) in tags {
        more.extend(["-metadata".to_owned(), format!("{name}={value}")]);
    }
    let more: Vec<_> = more.iter().map(String::as_str).collect();
    make(arguments, &more, path)
}

fn songs(found: &[Found]) -> io::Result<Vec<Song>> {
    let read: io::Result<Vec<_>> = found.iter().map(Found::read).collect();
    Ok(read?.into_iter().flatten().collect())
}

#[test]
fn every_format_tells_the_same() -> io::Result<()> {
    let drive = tempfile::tempdir()?;
    let formats = ["flac", "m4a", "mp3", "ogg", "opus"];
    for format in formats {
        let tags = [
            ("title", "Marée"),
            ("artist", "Ada et Bo"),
            ("album_artist", "Ada"),
            ("album", format),
            ("track", "3/12"),
            ("disc", "2/2"),
            ("date", "2004-05-01"),
            ("genre", "Folk"),
        ];
        tag(&drive.path().join(format!("song.{format}")), &tags)?;
    }
    let songs = songs(&drive::find(drive.path()))?;
    assert_eq!(songs.len(), formats.len());
    for song in &songs {
        assert_eq!(song.title, "Marée");
        assert_eq!(song.artist.as_deref(), Some("Ada et Bo"));
        assert_eq!(song.album_artist.as_deref(), Some("Ada"));
        assert_eq!(song.genre.as_deref(), Some("Folk"));
        assert_eq!((song.disc, song.track), (Some(2), Some(3)), "{song:?}");
        assert_eq!(song.year, Some(2004), "{song:?}");
        assert!(song.length.abs_diff(Duration::from_secs(1)) < Duration::from_millis(100));
    }
    Ok(())
}

#[test]
fn a_drive_without_tags_is_told_by_its_directories() -> io::Result<()> {
    let drive = tempfile::tempdir()?;
    let album = drive.path().join("Ada/Tides");
    for song in [
        "CD1/01 High Water.mp3",
        "CD1/02 Ebb.mp3",
        "CD2/01 Low Water.mp3",
    ] {
        tag(&album.join(song), &[])?;
    }
    tag(&album.join("CD1/._01 High Water.mp3"), &[])?;
    tag(&drive.path().join("$RECYCLE.BIN/$R1.mp3"), &[])?;
    fs::write(album.join("CD1/03 Not music.mp3"), "words")?;
    let library = Library::new(songs(&drive::find(drive.path()))?);
    assert_eq!(library.albums.len(), 1);
    let album = &library.albums[0];
    assert_eq!(album.title.as_deref(), Some("Tides"));
    assert_eq!(album.artist.as_deref(), Some("Ada"));
    let titles: Vec<_> = album.songs.iter().map(|song| &*song.title).collect();
    assert_eq!(titles, ["High Water", "Ebb", "Low Water"]);
    Ok(())
}

#[test]
fn the_cover_is_in_the_file_or_else_beside_it() -> io::Result<()> {
    let drive = tempfile::tempdir()?;
    make_with(TONE_AND_COVER, &drive.path().join("1.flac"), &[])?;
    tag(&drive.path().join("2.flac"), &[])?;
    for (name, content) in [
        ("back.jpg", "back"),
        ("folder.jpg", "folder"),
        ("Cover.JPG", "cover"),
    ] {
        fs::write(drive.path().join(name), content)?;
    }
    let found = drive::find(drive.path());
    let inside = found[0].cover()?.unwrap_or_default();
    assert!(inside.starts_with(&[0xff, 0xd8]), "not a JPEG");
    assert_eq!(found[1].cover()?.as_deref(), Some(&b"cover"[..]));
    tag(&drive.path().join("Disc 1/1.flac"), &[])?;
    let on_disc = drive::find(&drive.path().join("Disc 1"));
    assert_eq!(on_disc[0].cover()?.as_deref(), Some(&b"cover"[..]));
    Ok(())
}

#[test]
fn the_words_beside_a_song_come_before_those_in_it() -> io::Result<()> {
    let drive = tempfile::tempdir()?;
    for name in ["1.flac", "2.flac"] {
        tag(&drive.path().join(name), &[("LYRICS", "Inside")])?;
    }
    tag(&drive.path().join("3.flac"), &[])?;
    fs::write(drive.path().join("1.lrc"), "[00:01.00]Beside")?;
    let words = |found: &Found| -> io::Result<_> {
        let lyrics = found.lyrics()?;
        Ok(lyrics.map(|it| it.lines()[0].text.clone()))
    };
    let words: io::Result<Vec<_>> = drive::find(drive.path()).iter().map(words).collect();
    let expected = [Some("Beside".to_owned()), Some("Inside".to_owned()), None];
    assert_eq!(words?, expected);
    Ok(())
}

#[test]
fn a_damaged_song_is_told_by_its_name() -> io::Result<()> {
    let drive = tempfile::tempdir()?;
    let path = drive.path().join("Song.flac");
    tag(&path, &[("title", "Tag")])?;
    let whole = fs::read(&path)?;
    fs::write(&path, &whole[..20])?;
    let songs = songs(&drive::find(drive.path()))?;
    let titles: Vec<_> = songs.iter().map(|song| &*song.title).collect();
    assert_eq!(titles, ["Song"]);
    Ok(())
}

#[test]
fn a_song_keeps_its_identifier_on_another_console() -> io::Result<()> {
    let (one, other) = (tempfile::tempdir()?, tempfile::tempdir()?);
    tag(&one.path().join("a/song.flac"), &[])?;
    fs::create_dir(other.path().join("a"))?;
    fs::copy(
        one.path().join("a/song.flac"),
        other.path().join("a/song.flac"),
    )?;
    let (one, other) = (drive::find(one.path()), drive::find(other.path()));
    assert_eq!(one[0].id, other[0].id);
    Ok(())
}
