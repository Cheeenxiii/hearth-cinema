//! The pictures of what is on a drive: those that its owner put beside the
//! films, named as media centres name them, or else taken from the films.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use ffmpeg_next::format::{self, context::Input, stream::Disposition};
use ffmpeg_next::{Stream, codec, frame};
use uuid::Uuid;

use crate::drive::{Contents, Files, Found};
use crate::frames::{self, Frames};
use crate::library::{self, Library, Pictures};
use crate::pictures::Kind;
use crate::title::{self, Named};

const IMAGES: [&str; 3] = ["jpeg", "jpg", "png"];
/// In bytes: more is no poster, and would fill the memory.
const LARGEST: u64 = 32 << 20;
/// How the pictures of a directory are named, the best first.
const POSTERS: [&str; 5] = ["poster", "folder", "cover", "movie", "show"];
const BACKDROPS: [&str; 3] = ["fanart", "backdrop", "background"];
const LOGOS: [&str; 2] = ["clearlogo", "logo"];
const STILLS: [&str; 1] = ["thumb"];
/// Where a film is looked at for a picture that shows something, as parts of
/// its length: after the opening, and before what would spoil it.
const LOOKED_AT: [f64; 4] = [0.15, 0.22, 0.29, 0.36];
/// A picture shows something from this mean and this deviation of its
/// brightness, which goes up to 255.
const BRIGHT_ENOUGH: f64 = 40.0;
const VARIED_ENOUGH: f64 = 35.0;
/// How wide a picture is when its brightness is measured.
const MEASURED_WIDTH: u32 = 160;
/// The packets of a cover come before those of the film.
const PACKETS_BEFORE_COVER: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Frame(#[from] frames::Error),
    #[error("the film is not read: {0}")]
    Film(#[from] ffmpeg_next::Error),
    #[error("the picture is not read: {0}")]
    Disk(#[from] io::Error),
    #[error("the film has no cover")]
    NoCover,
}

/// Where a picture is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Art {
    pub place: Place,
    /// The file of the image, or of the film.
    pub path: PathBuf,
    /// Changes with the file.
    version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In a file of its own.
    Image,
    /// In a film, to which its maker gave a cover.
    Cover,
    /// Any moment of a film that shows something.
    Frame,
}

/// The images that belong to a video, or to all that a directory holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Images {
    poster: Option<Art>,
    backdrop: Option<Art>,
    logo: Option<Art>,
    still: Option<Art>,
}

/// By what they are of.
pub type Gallery = HashMap<(Kind, String), Art>;

/// The images of one directory, by their names in lower case, without
/// extension.
#[derive(Debug, Default)]
pub struct Listing(HashMap<String, PathBuf>);

impl Listing {
    /// Takes a file that is an image.
    pub fn add(&mut self, file: &Path) {
        let part = |part: Option<&OsStr>| Some(part?.to_str()?.to_lowercase());
        let (stem, extension) = (part(file.file_stem()), part(file.extension()));
        if let (Some(stem), Some(extension)) = (stem, extension)
            && IMAGES.contains(&extension.as_str())
        {
            self.0.insert(stem, file.to_owned());
        }
    }

    /// Those of the whole directory.
    pub fn of_directory(&self) -> Images {
        self.named("")
    }

    /// Those of a video, whose names start with its own. The one that has just
    /// its name is a poster, or the still of an episode.
    pub fn of_video(&self, stem: &str) -> Images {
        let stem = stem.to_lowercase();
        let mut images = self.named(&format!("{stem}-"));
        let plain = self.0.get(&stem).and_then(|path| Art::image(path));
        images.poster = images.poster.or_else(|| plain.clone());
        images.still = images.still.or(plain);
        images
    }

    fn named(&self, prefix: &str) -> Images {
        let first = |names: &[&str]| {
            let mut paths = names
                .iter()
                .filter_map(|name| self.0.get(&format!("{prefix}{name}")));
            paths.find_map(|path| Art::image(path))
        };
        Images {
            poster: first(&POSTERS),
            backdrop: first(&BACKDROPS),
            logo: first(&LOGOS),
            still: first(&STILLS),
        }
    }
}

impl Art {
    /// A version of a picture that a server gave, in a file.
    pub fn of_server(path: PathBuf, version: String) -> Self {
        Self {
            place: Place::Image,
            path,
            version,
        }
    }

    /// This picture, shown instead of one with that version.
    pub fn in_place_of(self, version: String) -> Self {
        Self { version, ..self }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    fn image(path: &Path) -> Option<Self> {
        let about = fs::metadata(path).ok()?;
        let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let parts = [
            path.as_os_str().as_encoded_bytes(),
            &about.len().to_le_bytes(),
            &changed.as_nanos().to_le_bytes(),
        ];
        let version = Uuid::new_v5(&Uuid::NAMESPACE_URL, &parts.concat());
        (about.len() <= LARGEST).then(|| Self {
            place: Place::Image,
            path: path.to_owned(),
            version: version.simple().to_string(),
        })
    }

    fn in_film(place: Place, film: &Found) -> Self {
        Self {
            place,
            path: film.path.clone(),
            version: film.id.replace('-', ""),
        }
    }

    /// Whether it takes long to read, and is worth keeping.
    pub fn is_slow(&self) -> bool {
        self.place != Place::Image
    }

    /// The file of the picture. A frame is at most `width` wide.
    pub fn read(&self, width: u32) -> Result<Vec<u8>, Error> {
        match self.place {
            Place::Image => Ok(fs::read(&self.path)?),
            Place::Cover => cover(&self.path),
            Place::Frame => {
                let mut frames = Frames::open(&self.path)?;
                Ok(frames::jpeg(&telling_frame(&mut frames, width)?)?)
            }
        }
    }
}

impl Images {
    /// These, and those of `others` that are missing.
    fn or(self, others: Self) -> Self {
        Self {
            poster: self.poster.or(others.poster),
            backdrop: self.backdrop.or(others.backdrop),
            logo: self.logo.or(others.logo),
            still: self.still.or(others.still),
        }
    }
}

/// Gives their pictures to the titles of a library. `read` gives what each file
/// holds, once it is known.
pub fn illustrate<'a>(
    library: &mut Library,
    files: &Files,
    read: impl Fn(&Found) -> Option<&'a Contents>,
) -> Gallery {
    let mut gallery = Gallery::new();
    let videos: HashMap<_, _> = files.videos.iter().map(|it| (it.id.as_str(), it)).collect();
    let mut beside = HashMap::<_, usize>::new();
    for video in &files.videos {
        *beside.entry(video.path.parent()).or_default() += 1;
    }
    let frame = |video: &Found| match read(video) {
        Some(Contents::Video(_)) => Some(Art::in_film(Place::Frame, video)),
        _ => None,
    };
    let cover = |video: &Found| match read(video) {
        Some(Contents::Video(written)) if written.has_cover => {
            Some(Art::in_film(Place::Cover, video))
        }
        _ => None,
    };
    for title in &mut library.titles {
        let episodes = library.episodes.get_mut(&title.id);
        let of_series = episodes.as_ref().and_then(|episodes| episodes.first());
        let first = of_series.map_or(&title.id, |episode| &episode.video);
        let Some(&first) = videos.get(first.as_str()) else {
            continue;
        };
        let images = if title.kind == library::Kind::Series {
            of_series_named(&title.name, first, files)
        } else if beside[&first.path.parent()] == 1 {
            first.images.clone().or(around(first, files))
        } else {
            first.images.clone()
        };
        let mut hang = |kind, art: Option<Art>| {
            let art = art?;
            let version = art.version.clone();
            gallery.insert((kind, title.id.clone()), art);
            Some(version)
        };
        let poster = images.poster.or_else(|| cover(first));
        let backdrop = images.backdrop.or_else(|| frame(first));
        title.pictures = Pictures {
            poster: hang(Kind::Poster, poster),
            backdrop: hang(Kind::Backdrop, backdrop),
            logo: hang(Kind::Logo, images.logo),
        };
        for episode in episodes.into_iter().flatten() {
            let Some(&video) = videos.get(episode.video.as_str()) else {
                continue;
            };
            let still = video.images.still.clone();
            if let Some(still) = still.or_else(|| frame(video)) {
                episode.episode.still = Some(still.version.clone());
                gallery.insert((Kind::Still, video.id.clone()), still);
            }
        }
    }
    gallery
}

/// The images of the directory of a video, unless it is the drive itself.
fn around(video: &Found, files: &Files) -> Images {
    let directory = video.directories().next();
    let images = directory.and_then(|directory| files.directories.get(directory));
    images.cloned().unwrap_or_default()
}

/// The images of the directories that have the name of a series, the closest
/// to its episodes first.
fn of_series_named(series: &str, episode: &Found, files: &Files) -> Images {
    episode
        .directories()
        .filter(|directory| is_of_series(directory, series))
        .filter_map(|directory| files.directories.get(directory).cloned())
        .fold(Images::default(), Images::or)
}

/// Whether a directory has the name of a series.
pub fn is_of_series(directory: &Path, series: &str) -> bool {
    let name = directory.file_name().and_then(OsStr::to_str);
    name.is_some_and(|name| {
        let of_season = title::season_of(name).map(|(series, _)| series);
        let name = of_season.unwrap_or_else(|| Named::read(name).title);
        name.to_lowercase() == series.to_lowercase()
    })
}

/// Whether the maker of a film gave it an upright cover, in a format that the
/// view reads.
pub fn has_cover(film: &Input) -> bool {
    cover_of(film).is_some_and(|stream| {
        if ![codec::Id::MJPEG, codec::Id::PNG].contains(&stream.parameters().id()) {
            return false;
        }
        let decoder = codec::Context::from_parameters(stream.parameters())
            .and_then(|context| context.decoder().video());
        decoder.is_ok_and(|cover| cover.height() > cover.width())
    })
}

fn cover_of(film: &Input) -> Option<Stream<'_>> {
    film.streams()
        .find(|stream| stream.disposition().contains(Disposition::ATTACHED_PIC))
}

fn cover(film: &Path) -> Result<Vec<u8>, Error> {
    let mut film = format::input(film)?;
    let cover = cover_of(&film).ok_or(Error::NoCover)?.index();
    let mut packets = film.packets().take(PACKETS_BEFORE_COVER);
    let (_, packet) = packets
        .find(|(stream, _)| stream.index() == cover)
        .ok_or(Error::NoCover)?;
    Ok(packet.data().ok_or(Error::NoCover)?.to_owned())
}

/// The first frame that shows something, or the one that shows the most.
fn telling_frame(film: &mut Frames, width: u32) -> Result<frame::Video, frames::Error> {
    let length = film.length().unwrap_or_default();
    let mut best: Option<(f64, frame::Video)> = None;
    let mut missing = frames::Error::NoPicture;
    for part in LOOKED_AT {
        let looked_at = film.at(length * part);
        let looked_at = looked_at.and_then(|frame| {
            // The same moment is chosen for every width.
            let small = film.shown(&frame, MEASURED_WIDTH)?;
            Ok((brightness(&small), frame))
        });
        let ((mean, deviation), frame) = match looked_at {
            Ok(looked_at) => looked_at,
            Err(error) => {
                missing = error;
                continue;
            }
        };
        if mean >= BRIGHT_ENOUGH && deviation >= VARIED_ENOUGH {
            return film.shown(&frame, width);
        }
        if best.as_ref().is_none_or(|(most, _)| deviation > *most) {
            best = Some((deviation, frame));
        }
    }
    let (_, frame) = best.ok_or(missing)?;
    film.shown(&frame, width)
}

/// The mean and the deviation of the brightness of a frame in RGB.
fn brightness(frame: &frame::Video) -> (f64, f64) {
    let row = frame.width() as usize * 3;
    let lines = frame.data(0).chunks(frame.stride(0));
    let (mut count, mut sum, mut squares) = (0.0, 0.0, 0.0);
    for pixel in lines
        .take(frame.height() as usize)
        .flat_map(|line| line[..row].chunks_exact(3))
    {
        let [red, green, blue] = [pixel[0], pixel[1], pixel[2]].map(f64::from);
        let light = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
        count += 1.0;
        sum += light;
        squares += light * light;
    }
    let mean = sum / count;
    (mean, (squares / count - mean * mean).max(0.0).sqrt())
}
