//! What is written in the file of a song.

use std::error::Error;
use std::fs::File;
use std::io::{self, BufReader};
use std::path::Path;
use std::time::Duration;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::properties::FileProperties;
use lofty::tag::{ItemKey, Tag};

/// What the file does not tell is `None`, never empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// Who made the album, when some of its songs have other artists.
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub disc: Option<u32>,
    pub track: Option<u32>,
    pub year: Option<u32>,
    pub length: Duration,
}

/// `None` when the file is not music.
pub fn read(path: &Path) -> io::Result<Option<Tags>> {
    let Some(file) = open(path, false)? else {
        return Ok(None);
    };
    let length = file.properties().duration();
    let Some(tag) = tag(&file) else {
        return Ok(Some(Tags {
            length,
            ..Tags::default()
        }));
    };
    let text = |key| {
        let text = tag.get_string(key)?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let year = |key| text(key)?.get(..4)?.parse().ok().filter(|&it| it > 0);
    // A number can come with a total: `3/12`.
    let number = |key| leading_number(&text(key)?).filter(|&it| it > 0);
    Ok(Some(Tags {
        title: text(ItemKey::TrackTitle),
        artist: text(ItemKey::TrackArtist),
        album: text(ItemKey::AlbumTitle),
        album_artist: text(ItemKey::AlbumArtist),
        genre: text(ItemKey::Genre),
        disc: number(ItemKey::DiscNumber),
        track: number(ItemKey::TrackNumber),
        // A date starts with its year: `2004-05-01`, `20040501`.
        year: year(ItemKey::RecordingDate).or_else(|| year(ItemKey::Year)),
        length,
    }))
}

/// The picture of the album in the file, as it is written there.
pub fn cover(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let Some(file) = open(path, true)? else {
        return Ok(None);
    };
    let pictures = tag(&file).map(Tag::pictures).unwrap_or_default();
    let front = pictures
        .iter()
        .find(|it| it.pic_type() == PictureType::CoverFront);
    Ok(front.or(pictures.first()).map(|it| it.data().to_vec()))
}

/// The words of the song in the file, timed or not.
pub fn lyrics(path: &Path) -> io::Result<Option<String>> {
    let Some(file) = open(path, false)? else {
        return Ok(None);
    };
    let words = tag(&file).and_then(|tag| {
        tag.get_string(ItemKey::Lyrics)
            .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
    });
    Ok(words.map(str::to_owned))
}

/// `None` when the file is not music. One that is damaged may still play, and
/// tells nothing.
fn open(path: &Path, with_pictures: bool) -> io::Result<Option<TaggedFile>> {
    let options = ParseOptions::new().read_cover_art(with_pictures);
    // The content tells the format, not the name.
    let probe = Probe::new(BufReader::new(File::open(path)?))
        .options(options)
        .guess_file_type()?;
    let Some(format) = probe.file_type() else {
        return Ok(None);
    };
    match probe.read() {
        Ok(file) => Ok(Some(file)),
        Err(error) => match failure_of_drive(&error) {
            Some(kind) => Err(io::Error::new(kind, error)),
            None => Ok(Some(TaggedFile::new(
                format,
                FileProperties::default(),
                Vec::new(),
            ))),
        },
    }
}

/// `None` when it is the file that is wrong.
fn failure_of_drive(error: &(dyn Error + 'static)) -> Option<io::ErrorKind> {
    let kind = match error.downcast_ref::<io::Error>() {
        Some(failure) => failure.kind(),
        None => return failure_of_drive(error.source()?),
    };
    // A wrong size in a file leads past its end, or before its start.
    let is_of_file = matches!(
        kind,
        io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData
    );
    (!is_of_file).then_some(kind)
}

fn tag(file: &TaggedFile) -> Option<&Tag> {
    file.primary_tag().or_else(|| file.first_tag())
}

fn leading_number(text: &str) -> Option<u32> {
    let end = text.find(|it: char| !it.is_ascii_digit());
    text[..end.unwrap_or(text.len())].parse().ok()
}
