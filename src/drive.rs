//! The films and the series on the drives plugged into the console, told by the
//! names of their files and by what is written in them.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ffmpeg_next::ffi::AV_TIME_BASE;
use ffmpeg_next::format;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;
use uuid::Uuid;

use crate::library::{
    self, Episode, EpisodeVideo, Kind, Library, Pictures, Started, Title, Watched, sort_key,
};
use crate::places::Place;
use crate::title::{self, Named, NamedEpisode};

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
/// The identifiers of the videos of a drive are made from their paths in it.
const NAMESPACE: Uuid = Uuid::from_u128(0x6c1f_5b0e_93f4_4d0a_8c57_2f1f_06b1_7e2d);

/// What is on the drives.
#[derive(Debug, Default)]
pub struct Drive {
    /// Without what the viewers did.
    library: Library,
    /// The file of each video, by its identifier in the library.
    files: HashMap<String, PathBuf>,
}

/// What is written in a file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Written {
    pub title: Option<String>,
    /// In seconds.
    pub length: Option<f64>,
}

/// A file of a drive.
#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    /// In the drive.
    place: PathBuf,
    /// The same on every console, and each time that the drive is plugged in.
    pub id: String,
    pub size: u64,
    pub changed: Option<Timestamp>,
}

/// The videos of the drives mounted at `roots`. One that two drives have at the
/// same place is told once.
pub fn find(roots: &[PathBuf]) -> Vec<Found> {
    let mut found = Vec::new();
    for root in roots {
        look_in(root, root, 0, &mut found);
    }
    found.sort_by(|one, other| one.place.cmp(&other.place));
    found.dedup_by(|one, other| one.place == other.place);
    found
}

impl Drive {
    /// Sorts out the videos found. `written` tells what is known to be written
    /// in one.
    pub fn new(found: &[Found], written: impl Fn(&Found) -> Written) -> Self {
        let mut drive = Self::default();
        let mut series = BTreeMap::<String, Series>::new();
        for video in found {
            let written = written(video);
            let id = video.id.clone();
            drive.files.insert(id.clone(), video.path.clone());
            let named = named(&video.place);
            match named.episode {
                Some(episode) => series
                    .entry(named.title.to_lowercase())
                    .or_insert_with(|| Series::new(&named.title))
                    .add(id, episode, named.year, video.changed, &written),
                None => drive.library.titles.push(Title {
                    name: title::of_file(written.title.as_deref(), stem(&video.place)),
                    year: named.year,
                    length: written.length,
                    added: video.changed,
                    ..title_of(id, Kind::Film)
                }),
            }
        }
        for (title, episodes) in series.into_values().map(Series::finish) {
            drive.library.episodes.insert(title.id.clone(), episodes);
            drive.library.titles.push(title);
        }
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

struct Series {
    title: Title,
    episodes: Vec<EpisodeVideo>,
}

impl Series {
    fn new(name: &str) -> Self {
        let id = Uuid::new_v5(
            &NAMESPACE,
            format!("series {}", name.to_lowercase()).as_bytes(),
        );
        Self {
            title: Title {
                name: name.to_owned(),
                ..title_of(id.to_string(), Kind::Series)
            },
            episodes: Vec::new(),
        }
    }

    fn add(
        &mut self,
        video: String,
        episode: NamedEpisode,
        year: Option<i16>,
        added: Option<Timestamp>,
        written: &Written,
    ) {
        self.title.year = self.title.year.or(year);
        self.title.added = self.title.added.max(added);
        self.title.length = self.title.length.or(written.length);
        self.episodes.push(EpisodeVideo {
            video,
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
    }
}

fn identifier(place: &Path) -> String {
    Uuid::new_v5(&NAMESPACE, place.as_os_str().as_encoded_bytes()).to_string()
}

fn stem(place: &Path) -> &str {
    place
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
}

/// What the name of a file tells, and those of its directories when it leaves
/// out the series or the season.
fn named(place: &Path) -> Named {
    let mut named = Named::read(stem(place));
    let directories = place.ancestors().skip(1);
    let mut names = directories.filter_map(|it| it.file_name()?.to_str());
    let nearest = names.next();
    let season = nearest.and_then(title::season_of);
    if named.episode.is_none() && season.is_some() {
        named.episode = counted(&named.title);
        if named.episode.is_some() {
            named.title.clear();
        }
    }
    let Some(episode) = &mut named.episode else {
        return named;
    };
    episode.season = episode.season.or(season);
    let series = if season.is_some() {
        names.next()
    } else {
        nearest
    };
    if named.title.is_empty() {
        let series = series.map(Named::read).unwrap_or_default();
        named.title = series.title;
        named.year = named.year.or(series.year);
    }
    named
}

/// The episode of a file that starts with its number, in the directory of a
/// season.
fn counted(name: &str) -> Option<NamedEpisode> {
    let (number, name) = name.split_once(' ').unwrap_or((name, ""));
    Some(NamedEpisode {
        season: None,
        number: number.trim_end_matches('.').parse().ok()?,
        name: name.trim_matches([' ', '-']).to_owned(),
    })
}

/// Finds the videos of a directory. What cannot be read is left out: the drive
/// may be damaged, or unplugged meanwhile.
fn look_in(root: &Path, directory: &Path, depth: usize, found: &mut Vec<Found>) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            warn!(%error, "a directory of the drive is not read");
            return;
        }
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // A link could lead out of the drive.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if name.starts_with('.') || found.len() >= MOST_VIDEOS {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() && depth < DEEPEST && !ASIDE.contains(&name.as_str()) {
            look_in(root, &path, depth + 1, found);
        } else if kind.is_file() && is_video(&path) && !is_sample(&name) {
            let Ok(place) = path.strip_prefix(root).map(Path::to_owned) else {
                continue;
            };
            let Ok(about) = entry.metadata() else {
                continue;
            };
            found.push(Found {
                id: identifier(&place),
                path,
                place,
                size: about.len(),
                changed: about.modified().ok().and_then(timestamp),
            });
        }
    }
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

/// Reads what is written in a file; `None` when it cannot be read.
pub fn written_in(file: &Path) -> Option<Written> {
    let video = format::input(file)
        .inspect_err(|error| warn!(%error, "a file of the drive cannot be read"))
        .ok()?;
    #[allow(clippy::cast_precision_loss)]
    let length = video.duration() as f64 / f64::from(AV_TIME_BASE);
    Some(Written {
        title: video.metadata().get("title").map(str::to_owned),
        length: (length > 0.0).then_some(length),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn drive(files: &[&str]) -> Result<Drive, Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        for file in files {
            let file = root.path().join(file);
            fs::create_dir_all(file.parent().ok_or("no directory")?)?;
            fs::write(file, "")?;
        }
        let found = find(&[root.path().to_owned()]);
        Ok(Drive::new(&found, |_| Written::default()))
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
