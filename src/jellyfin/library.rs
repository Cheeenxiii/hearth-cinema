//! Reads the films and the series of a viewer.

use std::collections::{HashMap, HashSet};

use jiff::Timestamp;
use tracing::warn;

use super::answers::{Item, ItemKind, Items};
use super::{Error, Result, Server, Session};
use crate::language::Language;
use crate::library::{
    Companion, Episode, EpisodeVideo, Kind, Library, Pictures, Started, Title, Watched,
};

const PER_PAGE: usize = 1000;
/// More than a viewer has under way.
const STARTED: &str = "50";
/// The episodes last watched, which tell when each series was.
const RECENT_EPISODES: &str = "500";

const TICKS_PER_SECOND: f64 = 10_000_000.0;

impl Server {
    /// Every film and series that this viewer may watch, whatever the
    /// collection that the server keeps it in.
    pub fn library(&self, session: &Session) -> Result<Library> {
        let catalogue =
            self.catalogue(session, "Movie,Series", Some("Overview,Genres,DateCreated"))?;
        let resumed = self.items(
            "UserItems/Resume",
            session,
            &[
                ("mediaTypes", "Video"),
                ("fields", "MediaSources"),
                ("limit", STARTED),
            ],
        )?;
        let next = self.items("Shows/NextUp", session, &[("limit", STARTED)])?;
        let recent = self.items(
            "Items",
            session,
            &[
                ("recursive", "true"),
                ("includeItemTypes", "Episode"),
                ("filters", "IsPlayed"),
                ("sortBy", "DatePlayed"),
                ("sortOrder", "Descending"),
                ("limit", RECENT_EPISODES),
            ],
        )?;
        let marks = catalogue
            .iter()
            .filter(|item| item.kind == ItemKind::Movie)
            .chain(resumed.iter().chain(&next).chain(&recent))
            .filter_map(|item| Some((item.id.clone(), item.user_data.mark()?)))
            .collect();
        let known = Known::new(&catalogue);
        let last_watched = known.last_watched(&recent);
        let started = known.started(resumed, next, &last_watched);
        let begun: HashSet<_> = started
            .iter()
            .map(|started| started.title.as_str())
            .collect();
        // The films do not depend on the television.
        let channels = match self.channels(session) {
            Err(Error::Refused) => return Err(Error::Refused),
            channels => channels
                .inspect_err(|error| warn!(%error, "the channels are not read"))
                .ok(),
        };
        let titles = catalogue
            .into_iter()
            .filter_map(|item| {
                let date = last_watched.get(&item.id).copied();
                let begun = begun.contains(item.id.as_str());
                title(item, date, begun)
            })
            .collect();
        Ok(Library {
            titles,
            started,
            channels,
            viewer: self.viewer(session)?,
            marks,
            ..Library::default()
        })
    }

    /// What someone who watches with the viewer shares.
    pub fn companion(&self, session: &Session) -> Result<Companion> {
        let films = self.catalogue(session, "Movie", None)?;
        let (watched, unwatched) = films.into_iter().partition(|film| {
            let data = &film.user_data;
            data.played || data.last_played_date.is_some() || data.playback_position_ticks > 0
        });
        let ids = |films: Vec<Item>| films.into_iter().map(|film| film.id).collect();
        Ok(Companion {
            watched: ids(watched),
            unwatched: ids(unwatched),
        })
    }

    /// The episodes of a series, in the order of [`Library::episodes`].
    pub fn episodes(&self, session: &Session, series: &str) -> Result<Vec<EpisodeVideo>> {
        let items = self.items(
            &format!("Shows/{series}/Episodes"),
            session,
            &[("fields", "Overview,MediaSources"), ("isMissing", "false")],
        )?;
        let mut episodes: Vec<_> = items.into_iter().map(episode_video).collect();
        episodes.sort_by_key(|video| (video.episode.is_special(), video.episode.season));
        Ok(episodes)
    }

    /// Every title of these kinds, with these fields beside the usual ones.
    fn catalogue(&self, session: &Session, kinds: &str, fields: Option<&str>) -> Result<Vec<Item>> {
        let mut titles = Vec::new();
        let mut known = HashSet::new();
        for start in (0..).step_by(PER_PAGE) {
            let (start, limit) = (start.to_string(), PER_PAGE.to_string());
            let mut query = vec![
                ("recursive", "true"),
                ("includeItemTypes", kinds),
                ("collapseBoxSetItems", "false"),
                ("sortBy", "SortName"),
                ("startIndex", &start),
                ("limit", &limit),
            ];
            query.extend(fields.map(|fields| ("fields", fields)));
            let page = self.items("Items", session, &query)?;
            // A title added meanwhile moves the others to the next page.
            let before = titles.len();
            titles.extend(
                page.into_iter()
                    .filter(|item| known.insert(item.id.clone())),
            );
            if titles.len() == before {
                break;
            }
        }
        Ok(titles)
    }

    pub(super) fn items(
        &self,
        path: &str,
        session: &Session,
        query: &[(&str, &str)],
    ) -> Result<Vec<Item>> {
        let mut whole = vec![
            ("userId", session.viewer.as_str()),
            ("enableTotalRecordCount", "false"),
        ];
        whole.extend(query);
        let answer: Items = self.common.get(path, &whole, Some(session))?;
        Ok(answer.items)
    }
}

/// The titles of the catalogue. What the viewer watches can go by another
/// identifier: that of another version of the film, or of another directory of
/// the series.
struct Known {
    titles: HashSet<String>,
    series: HashMap<String, String>,
}

impl Known {
    fn new(catalogue: &[Item]) -> Self {
        Self {
            titles: catalogue.iter().map(|item| item.id.clone()).collect(),
            series: catalogue
                .iter()
                .filter(|item| item.kind == ItemKind::Series)
                .map(|item| (item.name.clone(), item.id.clone()))
                .collect(),
        }
    }

    /// The title of the catalogue that a film or an episode belongs to.
    fn title_of(&self, item: &Item) -> Option<String> {
        match item.kind {
            ItemKind::Movie => [&item.id]
                .into_iter()
                .chain(item.media_sources.iter().map(|version| &version.id))
                .find(|id| self.titles.contains(*id))
                .cloned(),
            ItemKind::Episode => item
                .series_id
                .as_ref()
                .filter(|id| self.titles.contains(*id))
                .or_else(|| self.series.get(item.series_name.as_ref()?))
                .cloned(),
            ItemKind::Series | ItemKind::TvChannel | ItemKind::Other => None,
        }
    }

    /// When an episode of each series was last watched to its end.
    fn last_watched(&self, episodes: &[Item]) -> HashMap<String, Timestamp> {
        let mut last = HashMap::new();
        for episode in episodes {
            if let (Some(series), Some(date)) =
                (self.title_of(episode), episode.user_data.last_played_date)
            {
                let latest = last.entry(series).or_insert(date);
                *latest = date.max(*latest);
            }
        }
        last
    }

    /// What was stopped before its end, and the next episode of the other
    /// series; the last watched first.
    fn started(
        &self,
        resumed: Vec<Item>,
        next: Vec<Item>,
        last_watched: &HashMap<String, Timestamp>,
    ) -> Vec<Started> {
        let resumed = resumed.into_iter().filter_map(|item| {
            let title = self.title_of(&item)?;
            let stopped = item.user_data.last_played_date;
            // The viewer has gone on without it.
            let given_up = last_watched
                .get(&title)
                .is_some_and(|watched| stopped.is_some_and(|stopped| stopped < *watched));
            (!given_up).then_some((stopped, title, item))
        });
        let next = next.into_iter().filter_map(|item| {
            let title = self.title_of(&item)?;
            Some((last_watched.get(&title).copied(), title, item))
        });
        let mut seen = HashSet::new();
        let mut started: Vec<_> = resumed
            .chain(next)
            .filter(|(_, title, _)| seen.insert(title.clone()))
            .collect();
        started.sort_by_key(|(date, ..)| std::cmp::Reverse(*date));
        started
            .into_iter()
            .map(|(date, title, item)| start(title, item, date))
            .collect()
    }
}

fn start(title: String, item: Item, date: Option<Timestamp>) -> Started {
    Started {
        title,
        position: seconds(item.user_data.playback_position_ticks),
        length: item.run_time_ticks.map(seconds),
        date,
        on_drive: false,
        video: item.id.clone(),
        episode: (item.kind == ItemKind::Episode).then(|| episode(item)),
    }
}

fn episode_video(item: Item) -> EpisodeVideo {
    EpisodeVideo {
        video: item.id.clone(),
        synopsis: item.overview.clone(),
        length: item.run_time_ticks.map(seconds),
        // The file that is downloaded is that of the first version.
        size: item.media_sources.first().and_then(|version| version.size),
        position: seconds(item.user_data.playback_position_ticks),
        watched: item.user_data.played,
        date: item.user_data.last_played_date,
        on_drive: false,
        episode: episode(item),
    }
}

fn episode(item: Item) -> Episode {
    Episode {
        still: item.image_tags.get("Primary").cloned(),
        name: item.name,
        season: item.parent_index_number,
        number: item.index_number,
    }
}

/// `date` is when an episode of the series was last watched, and `begun` tells
/// that the viewer can go on with this title.
fn title(item: Item, date: Option<Timestamp>, begun: bool) -> Option<Title> {
    let kind = match item.kind {
        ItemKind::Movie => Kind::Film,
        ItemKind::Series => Kind::Series,
        ItemKind::Episode | ItemKind::TvChannel | ItemKind::Other => return None,
    };
    let date = item.user_data.last_played_date.max(date);
    let watched = if item.user_data.played {
        Watched::Whole(date)
    } else if begun || date.is_some() || item.user_data.played_percentage > 0.0 {
        Watched::Partly
    } else {
        Watched::Never
    };
    Some(Title {
        pictures: Pictures {
            poster: item.image_tags.get("Primary").cloned(),
            backdrop: item.backdrop_image_tags.first().cloned(),
            logo: item.image_tags.get("Logo").cloned(),
        },
        length: item.run_time_ticks.map(seconds),
        original_language: item
            .original_language
            .and_then(|codes| Language::read(codes.split(',').next()?)),
        id: item.id,
        kind,
        name: item.name,
        year: item.production_year,
        synopsis: item.overview,
        genres: item.genres,
        added: item.date_created,
        watched,
        is_listed: item.user_data.is_favorite,
        on_drive: false,
        is_downloaded: false,
    })
}

pub(super) fn seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND
}

pub(super) fn ticks(seconds: f64) -> i64 {
    (seconds * TICKS_PER_SECOND) as i64
}
