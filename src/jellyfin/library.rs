//! Reads the films and the series of a viewer.

use std::collections::{BTreeMap, HashSet};

use jiff::Timestamp;

use super::answers::{Item, ItemKind, Items};
use super::{Result, Server, Session};
use crate::library::{Episode, Kind, Library, Pictures, Started, Title, Watched};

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
        let resumed = self.items(
            "UserItems/Resume",
            session,
            &[("mediaTypes", "Video"), ("limit", STARTED)],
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
        let last_watched = last_watched(&recent);
        let titles = self
            .catalogue(session)?
            .into_iter()
            .filter_map(|item| title(item, &last_watched))
            .collect();
        Ok(Library {
            titles,
            started: started(resumed, next, &last_watched),
        })
    }

    fn catalogue(&self, session: &Session) -> Result<Vec<Item>> {
        let mut titles = Vec::new();
        loop {
            let page = self.items(
                "Items",
                session,
                &[
                    ("recursive", "true"),
                    ("includeItemTypes", "Movie,Series"),
                    ("fields", "Overview,Genres,DateCreated"),
                    ("sortBy", "SortName"),
                    ("startIndex", &titles.len().to_string()),
                    ("limit", &PER_PAGE.to_string()),
                ],
            )?;
            let last = page.len() < PER_PAGE;
            titles.extend(page);
            if last {
                return Ok(titles);
            }
        }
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

/// When an episode of each series was last watched.
fn last_watched(episodes: &[Item]) -> BTreeMap<String, Timestamp> {
    let mut last = BTreeMap::new();
    for episode in episodes {
        if let (Some(series), Some(date)) = (&episode.series_id, episode.user_data.last_played_date)
        {
            let latest = last.entry(series.clone()).or_insert(date);
            *latest = date.max(*latest);
        }
    }
    last
}

fn title(item: Item, last_watched: &BTreeMap<String, Timestamp>) -> Option<Title> {
    let kind = match item.kind {
        ItemKind::Movie => Kind::Film,
        ItemKind::Series => Kind::Series,
        ItemKind::Episode | ItemKind::Other => return None,
    };
    let date = item
        .user_data
        .last_played_date
        .max(last_watched.get(&item.id).copied());
    let watched = if item.user_data.played {
        Watched::Whole(date)
    } else if date.is_some() || item.user_data.playback_position_ticks > 0 {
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

/// What was stopped before its end, then the next episode of the other series;
/// the last watched first.
fn started(
    resumed: Vec<Item>,
    next: Vec<Item>,
    last_watched: &BTreeMap<String, Timestamp>,
) -> Vec<Started> {
    let mut seen = HashSet::new();
    let mut started: Vec<_> = resumed
        .into_iter()
        .chain(next)
        .filter_map(|item| {
            let title = match item.kind {
                ItemKind::Movie => item.id.clone(),
                ItemKind::Episode => item.series_id.clone()?,
                ItemKind::Series | ItemKind::Other => return None,
            };
            if !seen.insert(title.clone()) {
                return None;
            }
            let date = item
                .user_data
                .last_played_date
                .max(last_watched.get(&title).copied());
            let position = seconds(item.user_data.playback_position_ticks);
            let length = item.run_time_ticks.map(seconds);
            let episode = (item.kind == ItemKind::Episode).then(|| Episode {
                still: item.image_tags.get("Primary").cloned(),
                id: item.id,
                name: item.name,
                season: item.parent_index_number,
                number: item.index_number,
            });
            Some((
                date,
                Started {
                    title,
                    episode,
                    position,
                    length,
                },
            ))
        })
        .collect();
    started.sort_by(|(one, _), (other, _)| other.cmp(one));
    started.into_iter().map(|(_, started)| started).collect()
}

fn seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND
}
