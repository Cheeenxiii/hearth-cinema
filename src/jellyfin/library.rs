//! Reads the films and the series of a viewer.

use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::Timestamp;

use super::answers::{Configuration, Item, ItemKind, Items, SubtitleMode, User};
use super::{Result, Server, Session};
use crate::language::Language;
use crate::library::{Episode, EpisodeVideo, Kind, Library, Pictures, Started, Title, Watched};
use crate::tracks::{Taste, TastedSubtitles};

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
        let catalogue = self.catalogue(session)?;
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
        let known = Known::new(&catalogue);
        let last_watched = known.last_watched(&recent);
        let started = known.started(resumed, next, &last_watched);
        let begun: HashSet<_> = started
            .iter()
            .map(|started| started.title.as_str())
            .collect();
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
            episodes: BTreeMap::new(),
            taste: self.taste(session)?,
        })
    }

    /// The episodes of a series, in the order of [`Library::episodes`].
    pub fn episodes(&self, session: &Session, series: &str) -> Result<Vec<EpisodeVideo>> {
        let items = self.items(
            &format!("Shows/{series}/Episodes"),
            session,
            &[("fields", "Overview"), ("isMissing", "false")],
        )?;
        let mut episodes: Vec<_> = items.into_iter().map(episode_video).collect();
        episodes.sort_by_key(|video| (video.episode.is_special(), video.episode.season));
        Ok(episodes)
    }

    /// The voices and the subtitles that the viewer likes.
    fn taste(&self, session: &Session) -> Result<Taste> {
        let user: User = self.get("Users/Me", &[], Some(&session.token))?;
        Ok(taste(&user.configuration))
    }

    fn catalogue(&self, session: &Session) -> Result<Vec<Item>> {
        let mut titles = Vec::new();
        let mut known = HashSet::new();
        for start in (0..).step_by(PER_PAGE) {
            let page = self.items(
                "Items",
                session,
                &[
                    ("recursive", "true"),
                    ("includeItemTypes", "Movie,Series"),
                    ("collapseBoxSetItems", "false"),
                    ("fields", "Overview,Genres,DateCreated"),
                    ("sortBy", "SortName"),
                    ("startIndex", &start.to_string()),
                    ("limit", &PER_PAGE.to_string()),
                ],
            )?;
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

    fn items(&self, path: &str, session: &Session, query: &[(&str, &str)]) -> Result<Vec<Item>> {
        let mut whole = vec![
            ("userId", session.viewer.as_str()),
            ("enableTotalRecordCount", "false"),
        ];
        whole.extend(query);
        let answer: Items = self.get(path, &whole, Some(&session.token))?;
        Ok(answer.items)
    }
}

fn taste(liked: &Configuration) -> Taste {
    let language = |code: &Option<String>| Language::read(code.as_ref()?);
    Taste {
        // "OriginalLanguage" is not a language either.
        voices: language(&liked.audio_language_preference),
        subtitles: match liked.subtitle_mode {
            SubtitleMode::None | SubtitleMode::OnlyForced => TastedSubtitles::None,
            SubtitleMode::Whole => language(&liked.subtitle_language_preference)
                .map_or(TastedSubtitles::Console, TastedSubtitles::In),
        },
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
            ItemKind::Series | ItemKind::Other => None,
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
            .map(|(_, title, item)| start(title, item))
            .collect()
    }
}

fn start(title: String, item: Item) -> Started {
    Started {
        title,
        position: seconds(item.user_data.playback_position_ticks),
        length: item.run_time_ticks.map(seconds),
        video: item.id.clone(),
        episode: (item.kind == ItemKind::Episode).then(|| episode(item)),
    }
}

fn episode_video(item: Item) -> EpisodeVideo {
    EpisodeVideo {
        video: item.id.clone(),
        synopsis: item.overview.clone(),
        length: item.run_time_ticks.map(seconds),
        position: seconds(item.user_data.playback_position_ticks),
        watched: item.user_data.played,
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
        ItemKind::Episode | ItemKind::Other => return None,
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
    })
}

fn seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND
}

pub(super) fn ticks(seconds: f64) -> i64 {
    (seconds * TICKS_PER_SECOND) as i64
}
