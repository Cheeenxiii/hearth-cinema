//! The rows of titles of the home, drawn from the library and from what the
//! viewer watched.
//!
//! They are worked out here, so nothing about the viewer is sent anywhere and
//! the home opens without a network. Films and series are mixed. A title is
//! put forward once, except in the last rows, which hold everything. The rows
//! change from one day to the next, and never during the day.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::Timestamp;

use crate::library::{Kind, Library, Title, Watched};

/// A row with fewer titles is not worth its place.
const FEWEST: usize = 4;
const MOST: usize = 20;
const MOST_NEW: usize = 12;
const MOST_ALIKE: usize = 12;
const MOST_ROWS: usize = 9;

/// Ages, in days.
const NEW: f64 = 60.0;
const JUST_WATCHED: f64 = 45.0;
const FORGOTTEN: f64 = 365.0;
const LEFT_ASIDE: f64 = 90.0;

/// A film for an evening that is not long, in seconds.
const SHORT: f64 = 95.0 * 60.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub about: About,
    /// The places in [`Library::started`] for [`About::Started`], and in
    /// [`Library::titles`] for the others.
    pub items: Vec<usize>,
}

/// What the titles of a row have in common.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum About {
    Started,
    New,
    /// They are like this title of the library, watched lately.
    Like(usize),
    Genre(String),
    ShortFilms,
    NeverWatched,
    WatchedLongAgo,
    AllFilms,
    AllSeries,
}

/// The rows from top to bottom, of one kind of titles or of both. `seed` is
/// the same for a viewer during a day.
pub fn rows(library: &Library, only: Option<Kind>, now: Timestamp, seed: u64) -> Vec<Row> {
    let mut page = Page {
        library,
        only,
        now,
        chance: Chance(seed),
        shown: library
            .started
            .iter()
            .map(|started| started.title.as_str())
            .collect(),
        rows: Vec::new(),
    };
    let started: Vec<_> = library
        .started
        .iter()
        .enumerate()
        .filter(|(_, started)| {
            only.is_none_or(|kind| started.episode.is_some() == (kind == Kind::Series))
        })
        .map(|(index, _)| index)
        .collect();
    if !started.is_empty() {
        page.rows.push(Row {
            about: About::Started,
            items: started,
        });
    }
    let added = page.added_lately();
    page.put_forward(About::New, added);
    page.draw_ideas();
    for (about, kind) in [
        (About::AllFilms, Kind::Film),
        (About::AllSeries, Kind::Series),
    ] {
        let items: Vec<_> = page.titles(|title| title.kind == kind);
        if !items.is_empty() {
            page.rows.push(Row { about, items });
        }
    }
    page.rows
}

struct Page<'a> {
    library: &'a Library,
    only: Option<Kind>,
    now: Timestamp,
    chance: Chance,
    /// The titles already put forward.
    shown: HashSet<&'a str>,
    rows: Vec<Row>,
}

impl<'a> Page<'a> {
    fn titles(&self, wanted: impl Fn(&Title) -> bool) -> Vec<usize> {
        let titles = self.library.titles.iter().enumerate();
        titles
            .filter(|(_, title)| self.only.is_none_or(|kind| title.kind == kind) && wanted(title))
            .map(|(index, _)| index)
            .collect()
    }

    fn title(&self, index: usize) -> &'a Title {
        &self.library.titles[index]
    }

    /// Adds a row of the titles not shown yet, unless they are too few.
    fn put_forward(&mut self, about: About, items: Vec<usize>) {
        let library = self.library;
        let items: Vec<_> = items
            .into_iter()
            .filter(|&index| !self.shown.contains(library.titles[index].id.as_str()))
            .take(MOST)
            .collect();
        if items.len() >= FEWEST {
            self.shown
                .extend(items.iter().map(|&index| library.titles[index].id.as_str()));
            self.rows.push(Row { about, items });
        }
    }

    fn added_lately(&self) -> Vec<usize> {
        let age = |index| self.age(self.title(index).added).unwrap_or(f64::MAX);
        let mut added = self.titles(|title| {
            self.is_fresh(title) && self.age(title.added).is_some_and(|age| age <= NEW)
        });
        added.sort_by(|&one, &other| age(one).total_cmp(&age(other)));
        added.truncate(MOST_NEW);
        added
    }

    /// Draws the other rows by lot: the likeliest follow the viewer's tastes.
    fn draw_ideas(&mut self) {
        let mut ideas = self.ideas();
        let most = MOST_ROWS.min(2 + self.library.titles.len() / 8);
        while self.rows.len() < most && !ideas.is_empty() {
            let drawn = self.chance.pick(ideas.iter().map(|(weight, _)| *weight));
            let (_, about) = ideas.swap_remove(drawn);
            let items = self.items_about(&about);
            self.put_forward(about, items);
        }
    }

    /// What a row can be about, and how likely it is.
    fn ideas(&self) -> Vec<(f64, About)> {
        let mut just_watched: Vec<_> = self
            .library
            .titles
            .iter()
            .enumerate()
            .filter_map(|(index, title)| match title.watched {
                Watched::Whole(date) => Some((self.age(date)?, index)),
                _ => None,
            })
            .filter(|(age, _)| *age <= JUST_WATCHED)
            .collect();
        just_watched.sort_by(|(one, _), (other, _)| one.total_cmp(other));

        let tastes = self.tastes();
        let genres: BTreeSet<_> = self
            .library
            .titles
            .iter()
            .flat_map(|title| &title.genres)
            .collect();
        let genres = genres.into_iter().map(|genre| {
            let taste = tastes.get(genre.as_str()).copied().unwrap_or_default();
            (0.6 + 3.0 * taste, About::Genre(genre.clone()))
        });
        just_watched
            .into_iter()
            .take(2)
            .map(|(_, index)| (3.0, About::Like(index)))
            .chain(genres)
            .chain([
                (1.2, About::ShortFilms),
                (1.2, About::NeverWatched),
                (0.8, About::WatchedLongAgo),
            ])
            .collect()
    }

    /// The share of each genre in what the viewer watched.
    fn tastes(&self) -> BTreeMap<&'a str, f64> {
        let mut tastes = BTreeMap::new();
        let watched = self.titles(|title| title.watched != Watched::Never);
        for &index in &watched {
            let genres = &self.title(index).genres;
            for genre in genres {
                *tastes.entry(genre.as_str()).or_default() +=
                    1.0 / (genres.len() * watched.len()) as f64;
            }
        }
        tastes
    }

    fn items_about(&mut self, about: &About) -> Vec<usize> {
        let items = match about {
            About::Like(index) => return self.alike(*index),
            About::Genre(genre) => {
                self.titles(|title| self.is_fresh(title) && title.genres.contains(genre))
            }
            About::ShortFilms => self.titles(|title| {
                self.is_fresh(title)
                    && title.kind == Kind::Film
                    && title.length.is_some_and(|length| length <= SHORT)
            }),
            About::NeverWatched => self.titles(|title| {
                title.watched == Watched::Never
                    && self.age(title.added).is_some_and(|age| age > LEFT_ASIDE)
            }),
            About::WatchedLongAgo => self.titles(|title| self.is_forgotten(title)),
            About::Started | About::New | About::AllFilms | About::AllSeries => Vec::new(),
        };
        self.chance.shuffle(items)
    }

    /// The titles closest to one, by their genres, the rarest above all, and
    /// their time.
    fn alike(&self, index: usize) -> Vec<usize> {
        let mut carriers = BTreeMap::<_, usize>::new();
        for genre in self.library.titles.iter().flat_map(|title| &title.genres) {
            *carriers.entry(genre).or_default() += 1;
        }
        let model = self.title(index);
        let likeness = |title: &Title| {
            let shared = title
                .genres
                .iter()
                .filter(|genre| model.genres.contains(genre));
            let genres: f64 = shared
                .map(|genre| (1.0 + self.library.titles.len() as f64 / carriers[genre] as f64).ln())
                .sum();
            let same_time = title
                .year
                .zip(model.year)
                .is_some_and(|(one, other)| one.abs_diff(other) <= 5);
            genres + if same_time { 0.3 } else { 0.0 }
        };
        let mut alike: Vec<_> = self
            .titles(|title| title.id != model.id && self.is_fresh(title))
            .into_iter()
            .map(|index| (likeness(self.title(index)), index))
            .filter(|(likeness, _)| *likeness > 1.0)
            .collect();
        alike.sort_by(|(one, _), (other, _)| other.total_cmp(one));
        alike.truncate(MOST_ALIKE);
        alike.into_iter().map(|(_, index)| index).collect()
    }

    /// Whether the viewer has not watched it, or so long ago that it is new.
    fn is_fresh(&self, title: &Title) -> bool {
        title.watched == Watched::Never || self.is_forgotten(title)
    }

    fn is_forgotten(&self, title: &Title) -> bool {
        matches!(title.watched, Watched::Whole(date) if self.age(date).is_some_and(|age| age > FORGOTTEN))
    }

    /// In days.
    fn age(&self, date: Option<Timestamp>) -> Option<f64> {
        date.map(|date| self.now.duration_since(date).as_secs_f64() / 86_400.0)
    }
}

/// The same draws from the same seed (SplitMix64).
struct Chance(u64);

impl Chance {
    /// From 0 to 1, excluded.
    fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        (mixed >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// The place of one of these weights, the heavier the likelier.
    fn pick(&mut self, weights: impl ExactSizeIterator<Item = f64> + Clone) -> usize {
        let last = weights.len().saturating_sub(1);
        let mut left = self.draw() * weights.clone().sum::<f64>();
        weights
            .into_iter()
            .position(|weight| {
                left -= weight;
                left < 0.0
            })
            .unwrap_or(last)
    }

    fn shuffle(&mut self, items: Vec<usize>) -> Vec<usize> {
        let mut drawn: Vec<_> = items.into_iter().map(|item| (self.draw(), item)).collect();
        drawn.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        drawn.into_iter().map(|(_, item)| item).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use jiff::{SignedDuration, Timestamp};

    use super::{About, FEWEST, Row, rows};
    use crate::library::{Kind, Library, Pictures, Started, Title, Watched};

    const GENRES: [&str; 5] = ["Action", "Comedy", "Drama", "Horror", "Romance"];

    fn now() -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(24 * 20_000)
    }

    fn days_ago(days: i64) -> Option<Timestamp> {
        Some(now() - SignedDuration::from_hours(24 * days))
    }

    /// Of every genre, kind and age.
    fn title(index: usize) -> Title {
        Title {
            id: index.to_string(),
            kind: if index.is_multiple_of(3) {
                Kind::Series
            } else {
                Kind::Film
            },
            name: format!("Title {index}"),
            year: Some(2000),
            synopsis: String::new(),
            genres: vec![GENRES[index % GENRES.len()].to_owned()],
            length: Some(5400.0),
            added: days_ago(10 * index as i64 + 1),
            watched: Watched::Never,
            pictures: Pictures::default(),
        }
    }

    fn library(titles: usize) -> Library {
        Library {
            titles: (0..titles).map(title).collect(),
            started: Vec::new(),
        }
    }

    fn started(title: &str) -> Started {
        Started {
            title: title.to_owned(),
            episode: None,
            position: 60.0,
            length: None,
        }
    }

    fn holds_everything(row: &Row) -> bool {
        matches!(row.about, About::AllFilms | About::AllSeries)
    }

    #[test]
    fn a_title_is_put_forward_once() {
        let mut library = library(200);
        library.started = vec![started("4")];
        for seed in 0..100 {
            let mut shown = HashSet::from([4]);
            for row in rows(&library, None, now(), seed) {
                if row.about == About::Started || holds_everything(&row) {
                    continue;
                }
                assert!(row.items.len() >= FEWEST, "{row:?}");
                for item in row.items {
                    assert!(shown.insert(item), "{item} is there twice");
                }
            }
        }
    }

    #[test]
    fn the_page_starts_with_what_goes_on_and_ends_with_everything() {
        let mut library = library(100);
        library.started = vec![started("7")];
        let rows = rows(&library, None, now(), 1);
        assert_eq!(rows[0].about, About::Started);
        assert_eq!(rows[1].about, About::New);
        let [.., films, series] = &rows[..] else {
            panic!("{rows:?}");
        };
        assert_eq!(films.about, About::AllFilms);
        assert_eq!(series.about, About::AllSeries);
        assert_eq!(films.items.len() + series.items.len(), 100);
    }

    #[test]
    fn the_page_is_the_same_all_day() {
        let library = library(200);
        assert_eq!(
            rows(&library, None, now(), 1),
            rows(&library, None, now(), 1)
        );
        assert_ne!(
            rows(&library, None, now(), 1),
            rows(&library, None, now(), 2)
        );
    }

    #[test]
    fn a_small_library_has_only_the_rows_that_it_fills() {
        let abouts: Vec<_> = rows(&library(3), None, now(), 1)
            .into_iter()
            .map(|row| row.about)
            .collect();
        assert_eq!(abouts, [About::AllFilms, About::AllSeries]);
        assert_eq!(rows(&Library::default(), None, now(), 1), []);
    }

    #[test]
    fn a_title_just_watched_brings_those_like_it() {
        let mut library = library(200);
        library.titles[1].watched = Watched::Whole(days_ago(2));
        let alike = (0..100)
            .flat_map(|seed| rows(&library, None, now(), seed))
            .filter(|row| row.about == About::Like(1))
            .inspect(|row| {
                for &item in &row.items {
                    assert_ne!(item, 1);
                    assert_eq!(library.titles[item].genres, library.titles[1].genres);
                }
            })
            .count();
        assert!(alike > 50, "{alike}");
    }

    #[test]
    fn a_title_watched_this_year_is_not_put_forward() {
        let mut library = library(100);
        for title in &mut library.titles[..50] {
            title.watched = Watched::Whole(days_ago(100));
        }
        for seed in 0..100 {
            for row in rows(&library, None, now(), seed) {
                if !holds_everything(&row) {
                    assert!(row.items.iter().all(|&item| item >= 50), "{row:?}");
                }
            }
        }
    }

    #[test]
    fn a_page_of_films_has_only_films() {
        let mut library = library(100);
        library.started = vec![started("4")];
        let page = rows(&library, Some(Kind::Film), now(), 1);
        assert_eq!(page[0].about, About::Started);
        for row in &page[1..] {
            for &item in &row.items {
                assert_eq!(library.titles[item].kind, Kind::Film, "{row:?}");
            }
        }
        let page = rows(&library, Some(Kind::Series), now(), 1);
        assert!(page.iter().all(|row| row.about != About::Started));
    }
}
