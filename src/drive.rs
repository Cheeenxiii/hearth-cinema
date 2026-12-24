//! The films and the series on the drives plugged into the console, told by the
//! names of their files and by what is written in them, or beside them.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ffmpeg_next::ffi::AV_TIME_BASE;
use ffmpeg_next::format;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;
use uuid::Uuid;

use crate::artwork::{self, Gallery, Images, Listing};
use crate::descriptions::{self, Description, Nfo};
use crate::library::{
    self, Episode, EpisodeVideo, Kind, Library, Pictures, Started, Title, Watched, sort_key,
};
use crate::places::Place;
use crate::title::{self, Certainty, Named, NamedEpisode};

const VIDEOS: [&str; 14] = [
    "avi", "divx", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "ogv", "ts", "webm",
    "wmv",
];
/// Directories of what goes with a film without being one, and of the discs,
/// whose files are not films each.
const ASIDE: [&str; 9] = [
    "$recycle.bin",
    "bdmv",
    "behind the scenes",
    "extras",
    "featurettes",
    "sample",
    "system volume information",
    "trailers",
    "video_ts",
];
/// Deeper than any collection is sorted.
const DEEPEST: usize = 8;
/// More than a drive is expected to hold.
const MOST_VIDEOS: usize = 20_000;
/// The size, in bytes, under which a file is no video: `.ts` is also the
/// extension of a programming language.
const SMALLEST: u64 = 1 << 20;
/// The identifiers of the videos of a drive are made from their paths in it.
const NAMESPACE: Uuid = Uuid::from_u128(0x6c1f_5b0e_93f4_4d0a_8c57_2f1f_06b1_7e2d);

/// What is on the drives.
#[derive(Debug, Default)]
pub struct Drive {
    /// Without what the viewers did.
    library: Library,
    /// The file of each video, by its identifier in the library.
    files: HashMap<String, PathBuf>,
    gallery: Arc<Gallery>,
}

/// What a file holds, once it is read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Contents {
    Video(Written),
    /// It only has the name of a video.
    Other,
}

/// What is written in a video.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Written {
    pub title: Option<String>,
    /// In seconds.
    pub length: Option<f64>,
    /// Whether there is an upright picture, for a poster.
    pub has_cover: bool,
}

/// What was found on the drives.
#[derive(Debug, Default)]
pub struct Files {
    pub videos: Vec<Found>,
    /// The images of each directory that has some for all that it holds.
    pub directories: HashMap<PathBuf, Images>,
    /// The descriptions of the series, by the directories that hold them.
    pub series: HashMap<PathBuf, Nfo>,
}

/// The file of a video on a drive.
#[derive(Debug, Clone)]
pub struct Found {
    /// In UTF-8, which the libraries that read it want.
    pub path: PathBuf,
    /// In the drive.
    place: PathBuf,
    /// Made of its place and its size: the same on every console, and each time
    /// that the drive is plugged in.
    pub id: String,
    pub changed: Option<Timestamp>,
    /// Those that have its name.
    pub images: Images,
    /// Those that may tell what it is, the best first.
    pub descriptions: Vec<Nfo>,
}

impl Found {
    /// The directories it is in, the closest first and the drive itself last.
    pub fn around(&self) -> impl Iterator<Item = &Path> {
        let count = self.place.components().count();
        self.path.ancestors().skip(1).take(count)
    }

    /// The same without the drive itself.
    pub fn directories(&self) -> impl Iterator<Item = &Path> {
        let count = self.place.components().count() - 1;
        self.around().take(count)
    }
}

/// The videos of the drives mounted at `roots`. One that two drives have is told
/// once.
pub fn find(roots: &[PathBuf]) -> Files {
    let mut files = Files::default();
    for root in roots {
        look_in(root, root, 0, &mut files);
    }
    let videos = &mut files.videos;
    videos.sort_by(|one, other| (&one.place, &one.id).cmp(&(&other.place, &other.id)));
    videos.dedup_by(|one, other| one.id == other.id);
    files
}

impl Files {
    pub fn descriptions(&self) -> impl Iterator<Item = &Nfo> {
        let of_videos = self.videos.iter().flat_map(|video| &video.descriptions);
        self.series.values().chain(of_videos)
    }
}

impl Drive {
    /// Sorts out the videos found. `read` gives what each holds, and `told`
    /// what a description tells, once they are known.
    pub fn new<'a>(
        files: &Files,
        read: impl Fn(&Found) -> Option<&'a Contents>,
        told: impl Fn(&Nfo) -> Option<&'a Description>,
    ) -> Self {
        let found = &files.videos;
        let mut drive = Self::default();
        let mut episodes = Vec::new();
        let unknown = Written::default();
        for (video, named) in found.iter().zip(sort_out(found)) {
            let written = match read(video) {
                Some(Contents::Other) => continue,
                Some(Contents::Video(written)) => written,
                None => &unknown,
            };
            drive.files.insert(video.id.clone(), video.path.clone());
            match named.episode {
                Some(episode) => episodes.push((episode, video, written)),
                None => drive.library.titles.push(Title {
                    name: title::of_file(written.title.as_deref(), stem(&video.place)),
                    year: named.year,
                    length: written.length,
                    added: video.changed,
                    ..title_of(video.id.clone(), Kind::Film)
                }),
            }
        }
        for (title, episodes) in in_series(episodes) {
            drive.library.episodes.insert(title.id.clone(), episodes);
            drive.library.titles.push(title);
        }
        // By the names of the directories, before the titles have their own.
        drive.gallery = Arc::new(artwork::illustrate(&mut drive.library, files, &read));
        descriptions::describe(&mut drive.library, files, told);
        let titles = &mut drive.library.titles;
        titles.sort_by_cached_key(|title| sort_key(&title.name));
        drive
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The titles for a viewer. `place` tells where they are in a video.
    pub fn library(&self, place: impl Fn(&str) -> Option<Place>) -> Library {
        let mut library = self.library.clone();
        for title in &mut library.titles {
            let started = match library.episodes.get_mut(&title.id) {
                Some(episodes) => follow_series(title, episodes, &place),
                None => follow_film(title, place(&title.id)),
            };
            library.started.extend(started);
        }
        library.started.sort_by_key(|started| Reverse(started.date));
        library
    }

    /// The file of a video of the library.
    pub fn file(&self, video: &str) -> Option<&Path> {
        self.files.get(video).map(PathBuf::as_path)
    }

    /// Where the pictures of the library are.
    pub fn gallery(&self) -> Arc<Gallery> {
        Arc::clone(&self.gallery)
    }
}

fn follow_film(film: &mut Title, place: Option<Place>) -> Option<Started> {
    let place = place?;
    film.watched = if place.watched {
        Watched::Whole(Some(place.date))
    } else {
        Watched::Partly
    };
    (place.position > 0.0).then(|| Started {
        title: film.id.clone(),
        video: film.id.clone(),
        episode: None,
        position: place.position,
        length: film.length,
        date: Some(place.date),
    })
}

/// The viewer goes on with the last episode they watched, or with the one that
/// follows it.
fn follow_series(
    series: &mut Title,
    episodes: &mut [EpisodeVideo],
    place: impl Fn(&str) -> Option<Place>,
) -> Option<Started> {
    let mut last: Option<(Timestamp, usize)> = None;
    for (index, episode) in episodes.iter_mut().enumerate() {
        if let Some(place) = place(&episode.video) {
            episode.position = place.position;
            episode.watched = place.watched;
            last = last.max(Some((place.date, index)));
        }
    }
    let (date, last) = last?;
    series.watched = if episodes.iter().all(|episode| episode.watched) {
        Watched::Whole(Some(date))
    } else {
        Watched::Partly
    };
    let next = if episodes[last].position > 0.0 {
        &episodes[last]
    } else {
        library::episode_after(episodes, &episodes[last].video)?
    };
    Some(Started {
        date: Some(date),
        ..next.start(&series.id)
    })
}

/// Puts the episodes of each series together. Two series can have the same
/// name: only their years tell them apart.
fn in_series(
    found: Vec<(NamedEpisode, &Found, &Written)>,
) -> impl Iterator<Item = (Title, Vec<EpisodeVideo>)> {
    let mut years = HashMap::<String, BTreeSet<i16>>::new();
    for (episode, ..) in &found {
        let years = years.entry(episode.series.to_lowercase()).or_default();
        years.extend(episode.year);
    }
    let mut series = BTreeMap::<(String, Option<i16>), Series>::new();
    for (episode, video, written) in found {
        let name = episode.series.to_lowercase();
        let year = episode.year.filter(|_| years[&name].len() > 1);
        series
            .entry((name, year))
            .or_insert_with_key(|(name, year)| Series::new(&episode.series, name, *year))
            .add(episode, video, written);
    }
    series.into_values().map(Series::finish)
}

struct Series {
    title: Title,
    episodes: Vec<EpisodeVideo>,
}

impl Series {
    fn new(name: &str, key: &str, year: Option<i16>) -> Self {
        let key = format!("series {key} {}", year.unwrap_or_default());
        let id = Uuid::new_v5(&NAMESPACE, key.as_bytes()).to_string();
        Self {
            title: Title {
                name: name.to_owned(),
                ..title_of(id, Kind::Series)
            },
            episodes: Vec::new(),
        }
    }

    fn add(&mut self, episode: NamedEpisode, video: &Found, written: &Written) {
        self.title.year = self.title.year.or(episode.year);
        self.title.added = self.title.added.max(video.changed);
        self.title.length = self.title.length.or(written.length);
        self.episodes.push(EpisodeVideo {
            video: video.id.clone(),
            episode: Episode {
                name: episode.name,
                // Those that are only counted have a single one.
                season: Some(episode.season.unwrap_or(1)),
                number: Some(episode.number),
                still: None,
            },
            synopsis: String::new(),
            length: written.length,
            position: 0.0,
            watched: false,
        });
    }

    fn finish(mut self) -> (Title, Vec<EpisodeVideo>) {
        self.episodes.sort_by_key(|video| {
            let episode = &video.episode;
            (episode.is_special(), episode.season, episode.number)
        });
        (self.title, self.episodes)
    }
}

fn title_of(id: String, kind: Kind) -> Title {
    Title {
        id,
        kind,
        name: String::new(),
        year: None,
        synopsis: String::new(),
        genres: Vec::new(),
        length: None,
        added: None,
        watched: Watched::Never,
        pictures: Pictures::default(),
        original_language: None,
        is_listed: false,
        on_drive: true,
        is_downloaded: false,
    }
}

fn identifier(place: &Path, size: u64) -> String {
    let place = place.as_os_str().as_encoded_bytes();
    Uuid::new_v5(&NAMESPACE, &[place, &size.to_le_bytes()].concat()).to_string()
}

fn stem(place: &Path) -> &str {
    place
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
}

/// What the names tell of each video. Those that may be episodes are, when
/// others beside them are too.
fn sort_out(found: &[Found]) -> Vec<Named> {
    let mut sorted: Vec<_> = found.iter().map(named).collect();
    let key = |video: &Found, named: &Named| {
        let episode = named.episode.as_ref();
        let episode = episode.filter(|it| it.certainty == Certainty::Likely)?;
        let directory = video.path.parent()?.to_owned();
        // A film has the year when it was released; the episodes share one.
        let key = (directory, episode.series.to_lowercase(), named.year);
        Some((key, episode.number))
    };
    let mut beside = HashMap::<_, BTreeSet<u32>>::new();
    for (video, named) in found.iter().zip(&sorted) {
        if let Some((key, number)) = key(video, named) {
            beside.entry(key).or_default().insert(number);
        }
    }
    for (video, named) in found.iter().zip(&mut sorted) {
        let is_alone = key(video, named).is_some_and(|(key, _)| beside[&key].len() < 2);
        let is_doubtful = |it: &NamedEpisode| it.certainty == Certainty::Doubtful;
        if is_alone || named.episode.as_ref().is_some_and(is_doubtful) {
            named.episode = None;
        }
    }
    sorted
}

/// What the name of a file tells, and those of its directories when it leaves
/// out the series or the season. The last of them is the label of the drive.
fn named(video: &Found) -> Named {
    let mut named = Named::read(stem(&video.place));
    let mut names = video
        .around()
        .filter_map(|directory| directory.file_name()?.to_str());
    let nearest = names.next();
    let season = nearest.and_then(title::season_of);
    if named.episode.is_none() && season.is_some() {
        named.episode = counted(&named.title);
    }
    let Some(episode) = &mut named.episode else {
        return named;
    };
    let mut series = nearest;
    if let Some((name, season)) = season {
        episode.certainty = Certainty::Sure;
        episode.season = episode.season.or(Some(season));
        if episode.series.is_empty() {
            episode.series = name;
        }
        series = names.next();
    }
    let series = series.map(Named::read).unwrap_or_default();
    if episode.series.is_empty() {
        episode.series.clone_from(&series.title);
    }
    if episode.series.to_lowercase() == series.title.to_lowercase() {
        episode.year = episode.year.or(series.year);
    }
    named
}

/// The episode of a file that starts with its number, in the directory of a
/// season.
fn counted(name: &str) -> Option<NamedEpisode> {
    let (number, name) = name.split_once(' ').unwrap_or((name, ""));
    Some(NamedEpisode {
        series: String::new(),
        year: None,
        season: None,
        number: number.trim_end_matches('.').parse().ok()?,
        name: name.trim_matches([' ', '-']).to_owned(),
        certainty: Certainty::Sure,
    })
}

/// Finds the videos of a directory, and their images. What cannot be read is
/// left out: the drive may be damaged, or unplugged meanwhile.
fn look_in(root: &Path, directory: &Path, depth: usize, files: &mut Files) {
    if files.videos.len() >= MOST_VIDEOS {
        return;
    }
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            warn!(%error, "a directory of the drive is not read");
            return;
        }
    };
    let first = files.videos.len();
    let mut images = Listing::default();
    let mut descriptions = HashMap::new();
    let mut directories = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // A link could lead out of the drive.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() && depth < DEEPEST && !ASIDE.contains(&name.as_str()) {
            directories.push(path);
        } else if kind.is_file() && is_video(&path) && !is_sample(&name) {
            let about = entry.metadata().ok();
            let about = about.filter(|it| it.len() >= SMALLEST);
            if files.videos.len() < MOST_VIDEOS
                && let Some(about) = about
            {
                files.videos.extend(video(root, path, &about));
            }
        } else if kind.is_file() && name.ends_with(".nfo") {
            let name = stem(&path).to_lowercase();
            descriptions.extend(nfo(path, entry.metadata().ok()).map(|it| (name, it)));
        } else if kind.is_file() {
            images.add(&path);
        }
    }
    let videos = &mut files.videos[first..];
    let is_alone = videos.len() == 1;
    for video in videos {
        let stem = stem(&video.place);
        video.images = images.of_video(stem);
        let own = descriptions.get(&stem.to_lowercase());
        let of_all = descriptions.get("movie").filter(|_| is_alone);
        video.descriptions = own.into_iter().chain(of_all).cloned().collect();
    }
    if let Some(series) = descriptions.remove("tvshow") {
        files.series.insert(directory.to_owned(), series);
    }
    let around = images.of_directory();
    if around != Images::default() {
        files.directories.insert(directory.to_owned(), around);
    }
    for directory in directories {
        look_in(root, &directory, depth + 1, files);
    }
}

/// `None` when its path is not in UTF-8, in which it is remembered.
fn nfo(path: PathBuf, about: Option<Metadata>) -> Option<Nfo> {
    path.to_str()?;
    let about = about?;
    Some(Nfo {
        path,
        size: about.len(),
        changed: about.modified().ok().and_then(timestamp),
    })
}

fn video(root: &Path, path: PathBuf, about: &Metadata) -> Option<Found> {
    if path.to_str().is_none() {
        warn!("the name of a file of the drive is not in UTF-8");
        return None;
    }
    let place = path.strip_prefix(root).ok()?.to_owned();
    Some(Found {
        id: identifier(&place, about.len()),
        path,
        place,
        changed: about.modified().ok().and_then(timestamp),
        images: Images::default(),
        descriptions: Vec::new(),
    })
}

fn is_video(path: &Path) -> bool {
    let extension = path.extension().and_then(OsStr::to_str);
    extension.is_some_and(|it| VIDEOS.contains(&it.to_lowercase().as_str()))
}

/// An extract, which releases put beside the film.
fn is_sample(name: &str) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem == "sample" || stem.ends_with("-sample") || stem.ends_with(".sample")
}

fn timestamp(time: SystemTime) -> Option<Timestamp> {
    Timestamp::try_from(time).ok()
}

/// Reads what a file holds. An error comes from the drive.
pub fn read(file: &Path) -> Result<Contents, ffmpeg_next::Error> {
    let video = match format::input(file) {
        Ok(video) => video,
        Err(error @ ffmpeg_next::Error::Other { .. }) => return Err(error),
        Err(_) => return Ok(Contents::Other),
    };
    #[allow(clippy::cast_precision_loss)]
    let length = video.duration() as f64 / f64::from(AV_TIME_BASE);
    Ok(Contents::Video(Written {
        title: video.metadata().get("title").map(str::to_owned),
        length: (length > 0.0).then_some(length),
        has_cover: artwork::has_cover(&video),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn drive(files: &[&str]) -> Result<Drive, Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let label = root.path().join("LABEL");
        for file in files {
            let file = label.join(file);
            fs::create_dir_all(file.parent().ok_or("no directory")?)?;
            fs::File::create(file)?.set_len(SMALLEST)?;
        }
        Ok(Drive::new(&find(&[label]), |_| None, |_| None))
    }

    fn at(position: f64, watched: bool, second: i64) -> Option<Place> {
        Some(Place {
            position,
            watched,
            date: Timestamp::from_second(second).ok()?,
        })
    }

    fn names(drive: &Drive, kind: Kind) -> Vec<(&str, Option<i16>)> {
        let titles = drive.library.titles.iter();
        titles
            .filter(|title| title.kind == kind)
            .map(|title| (&*title.name, title.year))
            .collect()
    }

    #[test]
    fn films_are_found_wherever_they_are() -> TestResult {
        let drive = drive(&[
            "Sintel.2010.1080p.x264-NAME.mkv",
            "Films/Spring (2019)/Spring (2019).MP4",
            "Films/Spring (2019)/Spring (2019).srt",
            "Films/Spring (2019)/sample.mp4",
            "Films/Spring (2019)/Extras/The making.mp4",
            ".Trash-1000/files/Deleted.mkv",
            "Photos/holiday.jpg",
        ])?;
        assert_eq!(
            names(&drive, Kind::Film),
            [("Sintel", Some(2010)), ("Spring", Some(2019))]
        );
        let film = &drive.library.titles[1];
        let file = drive.file(&film.id).ok_or("no file")?;
        assert!(file.ends_with("Films/Spring (2019)/Spring (2019).MP4"));
        assert!(drive.library.next(&film.id).is_some());
        Ok(())
    }

    #[test]
    fn the_episodes_of_a_series_are_put_together() -> TestResult {
        let drive = drive(&[
            "Example.S01E02.The.Second.720p.mkv",
            "example S01E01.mkv",
            "Series/Example (2005)/Season 2/01 - The Third.mkv",
            "Series/Example (2005)/Specials/S00E01.mkv",
            "Series/Counted/Counted - 03 [1080p].mkv",
            "Series/Counted/Counted - 04 [1080p].mkv",
        ])?;
        assert_eq!(names(&drive, Kind::Film), []);
        assert_eq!(
            names(&drive, Kind::Series),
            [("Counted", None), ("Example", Some(2005))]
        );
        let id = &drive.library.titles[1].id;
        let episodes: Vec<_> = drive
            .library
            .episodes(id)
            .iter()
            .map(|it| (it.episode.season, it.episode.number, &*it.episode.name))
            .collect();
        assert_eq!(
            episodes,
            [
                (Some(1), Some(1), ""),
                (Some(1), Some(2), "The Second"),
                (Some(2), Some(1), "The Third"),
                (Some(0), Some(1), ""),
            ]
        );
        Ok(())
    }

    #[test]
    fn films_that_follow_each_other_are_not_a_series() -> TestResult {
        let drive = drive(&[
            "Example.Episode.1.The.Title.1999.1080p.mkv",
            "Example.Episode.4.Another.Title.1977.1080p.mkv",
            "Other - 2 (2000).mkv",
            "Other - 3 (2006).mkv",
            "One Episode 7.mkv",
            "4x4 (2019).mkv",
        ])?;
        assert_eq!(names(&drive, Kind::Series), []);
        assert_eq!(names(&drive, Kind::Film).len(), 6);
        Ok(())
    }

    #[test]
    fn a_series_is_named_by_what_tells_it() -> TestResult {
        let drive = drive(&[
            "S01E01.mkv",
            "Again (1978)/Again S01E01.mkv",
            "Again (2003)/Again (2003) S01E01.mkv",
            "Again.1978.S01E02.mkv",
            "An Example - Season 2/01 - Title.mkv",
            "Dated/Dated.S01E01.2013.1080p.mkv",
            "Dated/Dated.S02E01.2014.1080p.mkv",
        ])?;
        assert_eq!(names(&drive, Kind::Film), []);
        assert_eq!(
            names(&drive, Kind::Series),
            [
                ("Again", Some(1978)),
                ("Again", Some(2003)),
                ("Dated", None),
                ("An Example", None),
                ("LABEL", None),
            ]
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn what_no_library_can_open_is_left_out() -> TestResult {
        use std::os::unix::ffi::OsStrExt;

        let root = tempfile::tempdir()?;
        let latin = OsStr::from_bytes(b"Caf\xE9.mkv");
        for name in [latin, OsStr::new("Text.mkv"), OsStr::new("Film.mkv")] {
            fs::File::create(root.path().join(name))?.set_len(SMALLEST)?;
        }
        fs::write(root.path().join("script.ts"), "let a = 1;")?;
        let found = find(&[root.path().to_owned()]);
        let text = root.path().join("Text.mkv");
        assert_eq!(read(&text)?, Contents::Other);
        assert!(read(&root.path().join("gone.mkv")).is_err());
        let is_text = |video: &Found| (video.path == text).then_some(&Contents::Other);
        let drive = Drive::new(&found, is_text, |_| None);
        assert_eq!(names(&drive, Kind::Film), [("Film", None)]);
        Ok(())
    }

    #[test]
    fn the_viewer_goes_on_with_what_they_watched_last() -> TestResult {
        let drive = drive(&["Sintel.mkv", "S01E01.mkv", "S01E02.mkv", "S01E03.mkv"])?;
        let library = &drive.library;
        let film = library.titles[1].id.clone();
        let series = library.titles[0].id.clone();
        let [first, second, last] = library.episodes(&series) else {
            return Err("other episodes".into());
        };
        let started = |places: &[(&str, Option<Place>)]| -> Vec<_> {
            let place = |video: &str| {
                let place = places.iter().find(|(of, _)| *of == video)?;
                place.1.clone()
            };
            let started = drive.library(place).started.into_iter();
            started.map(|it| (it.video, it.position)).collect()
        };
        let watched = (&*first.video, at(0.0, true, 10));
        assert_eq!(started(&[]), []);
        assert_eq!(
            started(&[watched.clone(), (&film, at(70.0, false, 5))]),
            [(second.video.clone(), 0.0), (film.clone(), 70.0)]
        );
        assert_eq!(
            started(&[watched, (&last.video, at(90.0, false, 20))]),
            [(last.video.clone(), 90.0)]
        );
        assert_eq!(started(&[(&last.video, at(0.0, true, 20))]), []);
        assert_eq!(started(&[(&film, at(0.0, true, 20))]), []);
        Ok(())
    }

    #[test]
    fn a_video_keeps_its_identifier() -> TestResult {
        let files = ["Films/Sintel.mkv", "Example S01E01.mkv"];
        let ids = |drive: Drive| {
            let titles = drive.library.titles.into_iter();
            titles.map(|title| title.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(drive(&files)?), ids(drive(&files)?));
        Ok(())
    }
}
