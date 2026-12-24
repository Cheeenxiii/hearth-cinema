//! The rows of titles of the home, drawn from the library and from what the
//! viewer watched.
//!
//! They are worked out here, so nothing about the viewer is sent anywhere.
//! Films and series are mixed. A title is put forward once, except in the row
//! for two and in the last ones, which hold everything. The rows change from
//! one day to the next; during a day, only what is watched or added moves them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::Timestamp;

use crate::library::{Kind, Library, Title, Watched};

/// A row with fewer titles is not worth its place.
const FEWEST: usize = 4;
const MOST: usize = 20;
const MOST_NEW: usize = 12;
/// Few enough to choose quickly.
const MOST_TOGETHER: usize = 12;
pub const MOST_ALIKE: usize = 12;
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
    /// Films that neither the viewer nor their companion has watched.
    Together,
    New,
    /// Copied to the console, beside those that are on the server alone.
    Downloaded,
    /// On a drive, beside those of the server.
    OnDrive,
    /// They are like the title of this identifier, watched lately.
    Like(String),
    Genre(String),
    ShortFilms,
    NeverWatched,
    WatchedLongAgo,
    AllFilms,
    AllSeries,
}

/// The rows from top to bottom, of one kind of titles or of both. `day` is when
/// the day started, and `seed` is the same for a viewer until it ends.
pub fn rows(library: &Library, only: Option<Kind>, day: Timestamp, seed: u64) -> Vec<Row> {
    let mut page = Page {
        library,
        only,
        day,
        seed,
        shown: library
            .started
            .iter()
            .map(|started| started.title.as_str())
            .filter(|title| library.reminds_of(title))
            .collect(),
        rows: Vec::new(),
    };
    let started: Vec<_> = library
        .started
        .iter()
        .enumerate()
        .filter(|(_, started)| library.reminds_of(&started.title))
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
    page.suit_companion();
    page.show_all(About::Downloaded, |title| title.is_downloaded);
    let twins: HashSet<_> = library.twins.values().collect();
    page.show_all(About::OnDrive, |title| {
        title.on_drive || twins.contains(&title.id)
    });
    let added = page.added_lately();
    page.put_forward(About::New, added, MOST_NEW);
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

/// The titles closest to one, by their genres, the rarest above all, and their
/// time.
pub fn alike(library: &Library, id: &str) -> Vec<usize> {
    let Some(model) = library.title(id) else {
        return Vec::new();
    };
    let mut carriers = BTreeMap::<_, usize>::new();
    for genre in library.titles.iter().flat_map(|title| &title.genres) {
        *carriers.entry(genre).or_default() += 1;
    }
    let likeness = |title: &Title| {
        let shared = title
            .genres
            .iter()
            .filter(|genre| model.genres.contains(genre));
        let genres: f64 = shared
            .map(|genre| (1.0 + library.titles.len() as f64 / carriers[genre] as f64).ln())
            .sum();
        let same_time = title
            .year
            .zip(model.year)
            .is_some_and(|(one, other)| one.abs_diff(other) <= 5);
        genres + if same_time { 0.3 } else { 0.0 }
    };
    let mut alike: Vec<_> = library
        .titles
        .iter()
        .enumerate()
        .filter(|(_, title)| title.id != model.id)
        .map(|(index, title)| (likeness(title), index))
        .filter(|(likeness, _)| *likeness > 1.0)
        .collect();
    alike.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    alike.into_iter().map(|(_, index)| index).collect()
}

struct Page<'a> {
    library: &'a Library,
    only: Option<Kind>,
    day: Timestamp,
    seed: u64,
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
    fn put_forward(&mut self, about: About, items: Vec<usize>, most: usize) {
        let library = self.library;
        let items: Vec<_> = items
            .into_iter()
            .filter(|&index| !self.shown.contains(library.titles[index].id.as_str()))
            .take(most)
            .collect();
        if items.len() >= FEWEST {
            self.shown
                .extend(items.iter().map(|&index| library.titles[index].id.as_str()));
            self.rows.push(Row { about, items });
        }
    }

    /// The viewer has just brought them: even a single title has its place,
    /// unless there are no others.
    fn show_all(&mut self, about: About, is_brought: impl Fn(&Title) -> bool) {
        let library = self.library;
        if library.titles.iter().all(&is_brought) {
            return;
        }
        let mut items = self.titles(|title| is_brought(title) && !self.shown.contains(&*title.id));
        self.sort_by_age(&mut items);
        items.truncate(MOST);
        if !items.is_empty() {
            let ids = items.iter().map(|&index| &*library.titles[index].id);
            self.shown.extend(ids);
            self.rows.push(Row { about, items });
        }
    }

    /// Draws films for the viewer and their companion by lot: the likeliest are
    /// of genres that both watch.
    fn suit_companion(&mut self) {
        let Some(companion) = &self.library.companion else {
            return;
        };
        let tastes = [
            self.tastes(|title| title.watched != Watched::Never),
            self.tastes(|title| companion.watched.contains(&title.id)),
        ];
        let shared = |genre: &String| {
            let [one, other] = tastes
                .each_ref()
                .map(|tastes| tastes.get(genre.as_str()).copied().unwrap_or_default());
            one.min(other)
        };
        let mut films: Vec<_> = self
            .titles(|title| {
                title.kind == Kind::Film
                    && title.watched == Watched::Never
                    && companion.unwatched.contains(&title.id)
            })
            .into_iter()
            .map(|index| {
                let title = self.title(index);
                let taste: f64 = title.genres.iter().map(shared).sum();
                let drawn = self.draw("Together", &title.id);
                (drawn.powf(1.0 / (0.6 + 3.0 * taste)), index)
            })
            .collect();
        films.sort_by(|(one, _), (other, _)| other.total_cmp(one));
        films.truncate(MOST_TOGETHER);
        if !films.is_empty() {
            self.rows.push(Row {
                about: About::Together,
                items: films.into_iter().map(|(_, index)| index).collect(),
            });
        }
    }

    fn added_lately(&self) -> Vec<usize> {
        let mut added = self.titles(|title| {
            self.is_fresh(title) && self.age(title.added).is_some_and(|age| age <= NEW)
        });
        self.sort_by_age(&mut added);
        added
    }

    /// The last added first.
    fn sort_by_age(&self, titles: &mut [usize]) {
        let age = |index| self.age(self.title(index).added).unwrap_or(f64::MAX);
        titles.sort_by(|&one, &other| age(one).total_cmp(&age(other)));
    }

    /// Draws the other rows by lot: the likeliest follow the viewer's tastes.
    fn draw_ideas(&mut self) {
        let most = MOST_ROWS.min(2 + self.library.titles.len() / 8);
        for about in self.ideas() {
            if self.rows.len() >= most {
                break;
            }
            let (items, length) = match &about {
                About::Like(id) => (self.alike(id), MOST_ALIKE),
                _ => (self.shuffled(&about), MOST),
            };
            self.put_forward(about, items, length);
        }
    }

    /// What a row can be about, in an order drawn by lot.
    fn ideas(&self) -> Vec<About> {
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

        let tastes = self.tastes(|title| title.watched != Watched::Never);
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
        let mut ideas: Vec<_> = just_watched
            .into_iter()
            .take(2)
            .map(|(_, index)| (3.0, About::Like(self.title(index).id.clone())))
            .chain(genres)
            .chain([
                (1.2, About::ShortFilms),
                (1.2, About::NeverWatched),
                (0.8, About::WatchedLongAgo),
            ])
            // Sorted so, the heavier an idea, the likelier it comes early.
            .map(|(weight, about)| {
                let drawn = self.draw(&format!("{about:?}"), "");
                (drawn.powf(1.0 / weight), about)
            })
            .collect();
        ideas.sort_by(|(one, _), (other, _)| other.total_cmp(one));
        ideas.into_iter().map(|(_, about)| about).collect()
    }

    /// The share of each genre in what someone watched.
    fn tastes(&self, is_watched: impl Fn(&Title) -> bool) -> BTreeMap<&'a str, f64> {
        let mut tastes = BTreeMap::new();
        let watched = self.titles(is_watched);
        for &index in &watched {
            let genres = &self.title(index).genres;
            for genre in genres {
                *tastes.entry(genre.as_str()).or_default() +=
                    1.0 / (genres.len() * watched.len()) as f64;
            }
        }
        tastes
    }

    /// The titles that a row can be about, in an order drawn by lot.
    fn shuffled(&self, about: &About) -> Vec<usize> {
        let mut items = self.titles(|title| match about {
            About::Genre(genre) => self.is_fresh(title) && title.genres.contains(genre),
            About::ShortFilms => {
                self.is_fresh(title)
                    && title.kind == Kind::Film
                    && title.length.is_some_and(|length| length <= SHORT)
            }
            About::NeverWatched => {
                title.watched == Watched::Never
                    && self.age(title.added).is_some_and(|age| age > LEFT_ASIDE)
            }
            About::WatchedLongAgo => self.is_forgotten(title),
            _ => false,
        });
        let subject = format!("{about:?}");
        items.sort_by_cached_key(|&index| self.draw(&subject, &self.title(index).id).to_bits());
        items
    }

    /// From 0 to 1, excluded: the same all day for this title in this row,
    /// whatever else the library holds.
    fn draw(&self, subject: &str, title: &str) -> f64 {
        // FNV-1a, then the finalizer of SplitMix64.
        let bytes = subject.bytes().chain([0]).chain(title.bytes());
        let mut mixed = bytes.fold(self.seed ^ 0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        });
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        (mixed >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn alike(&self, id: &str) -> Vec<usize> {
        let wanted: HashSet<_> = self
            .titles(|title| self.is_fresh(title))
            .into_iter()
            .collect();
        let mut alike = alike(self.library, id);
        alike.retain(|index| wanted.contains(index));
        alike
    }

    /// Whether the viewer has not watched it, or so long ago that it is new.
    fn is_fresh(&self, title: &Title) -> bool {
        title.watched == Watched::Never || self.is_forgotten(title)
    }

    fn is_forgotten(&self, title: &Title) -> bool {
        matches!(title.watched, Watched::Whole(date) if self.age(date).is_some_and(|age| age > FORGOTTEN))
    }

    /// In days, at the start of this one.
    fn age(&self, date: Option<Timestamp>) -> Option<f64> {
        date.map(|date| self.day.duration_since(date).as_secs_f64() / 86_400.0)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashSet};

    use jiff::{SignedDuration, Timestamp};

    use super::{About, FEWEST, MOST_TOGETHER, Row, rows};
    use crate::library::{Companion, Kind, Library, Pictures, Started, Title, Watched};

    const GENRES: [&str; 5] = ["Action", "Comedy", "Drama", "Horror", "Romance"];

    fn today() -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(24 * 20_000)
    }

    fn days_ago(days: i64) -> Option<Timestamp> {
        Some(today() - SignedDuration::from_hours(24 * days))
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
            original_language: None,
            is_listed: false,
            on_drive: false,
            is_downloaded: false,
        }
    }

    fn library(titles: usize) -> Library {
        Library {
            titles: (0..titles).map(title).collect(),
            ..Library::default()
        }
    }

    fn started(title: &str) -> Started {
        Started {
            title: title.to_owned(),
            video: title.to_owned(),
            episode: None,
            position: 60.0,
            length: None,
            date: None,
            on_drive: false,
        }
    }

    fn holds_everything(row: &Row) -> bool {
        matches!(row.about, About::AllFilms | About::AllSeries)
    }

    #[test]
    fn a_drive_has_a_row_beside_a_server_only() {
        let mut library = library(20);
        library.titles[5].on_drive = true;
        let of_drives = |library: &Library| {
            let rows = rows(library, None, today(), 1).into_iter();
            rows.filter(|row| row.about == About::OnDrive)
                .map(|row| row.items)
                .collect::<Vec<_>>()
        };
        assert_eq!(of_drives(&library), [[5]]);
        let twin = library.titles[7].id.clone();
        library.twins.insert("copy".to_owned(), twin);
        assert_eq!(of_drives(&library), [[5, 7]]);
        for title in &mut library.titles {
            title.on_drive = true;
        }
        assert!(of_drives(&library).is_empty());
    }

    #[test]
    fn a_title_set_aside_goes_back_among_the_others() {
        let mut library = library(20);
        library.titles[5].on_drive = true;
        library.started.push(started("5"));
        let first = |library: &Library| rows(library, None, today(), 1).swap_remove(0).about;
        assert_eq!(first(&library), About::Started);
        library.set_aside.insert("5".to_owned());
        assert_eq!(first(&library), About::OnDrive);
    }

    #[test]
    fn films_for_two_are_new_to_both_and_to_their_tastes() {
        let mut library = library(200);
        // The genre of a title is that of its last digit.
        for index in [1, 2, 11, 22] {
            library.titles[index].watched = Watched::Partly;
        }
        let films = |ends: &str| {
            let films = library.titles.iter().filter(|it| it.kind == Kind::Film);
            films
                .map(|film| film.id.clone())
                .filter(|id| id.ends_with(|end| ends.contains(end)))
                .collect::<BTreeSet<_>>()
        };
        let companion = Companion {
            watched: films("3").into_iter().chain(["16".to_owned()]).collect(),
            unwatched: films("124567890")
                .into_iter()
                .filter(|id| id != "16")
                .collect(),
        };
        let unwatched = companion.unwatched.clone();
        library.companion = Some(companion);

        let mut of_both = 0;
        for seed in 0..100 {
            let rows = rows(&library, None, today(), seed);
            let row = rows.iter().find(|row| row.about == About::Together);
            let items = &row.unwrap_or_else(|| panic!("no films: {rows:?}")).items;
            assert_eq!(items.len(), MOST_TOGETHER);
            for title in items.iter().map(|&item| &library.titles[item]) {
                assert_eq!(title.watched, Watched::Never);
                assert!(unwatched.contains(&title.id));
                of_both += usize::from(title.genres[0] == GENRES[1]);
            }
        }
        assert!(of_both > 100 * MOST_TOGETHER / 4, "{of_both}");
    }

    #[test]
    fn a_title_is_put_forward_once() {
        let mut library = library(200);
        library.started = vec![started("4")];
        for seed in 0..100 {
            let mut shown = HashSet::from([4]);
            for row in rows(&library, None, today(), seed) {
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
        let rows = rows(&library, None, today(), 1);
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
    fn the_page_changes_with_the_day_and_not_with_a_film_watched() {
        let mut library = library(200);
        let before = rows(&library, None, today(), 1);
        assert_ne!(rows(&library, None, today(), 2), before);

        library.titles[1].watched = Watched::Whole(Some(today() + SignedDuration::from_hours(20)));
        let after = rows(&library, None, today(), 1);
        let kept = before
            .iter()
            .filter(|row| {
                after.iter().any(|other| {
                    let still = row.items.iter().filter(|item| other.items.contains(item));
                    other.about == row.about && still.count() * 4 >= row.items.len() * 3
                })
            })
            .count();
        assert!(kept + 2 >= before.len(), "{before:#?}\n{after:#?}");
    }

    #[test]
    fn a_small_library_has_only_the_rows_that_it_fills() {
        let abouts: Vec<_> = rows(&library(3), None, today(), 1)
            .into_iter()
            .map(|row| row.about)
            .collect();
        assert_eq!(abouts, [About::AllFilms, About::AllSeries]);
        assert_eq!(rows(&Library::default(), None, today(), 1), []);
    }

    #[test]
    fn a_title_just_watched_brings_those_like_it() {
        let mut library = library(200);
        library.titles[1].watched = Watched::Whole(days_ago(2));
        let alike = (0..100)
            .flat_map(|seed| rows(&library, None, today(), seed))
            .filter(|row| row.about == About::Like("1".to_owned()))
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
            for row in rows(&library, None, today(), seed) {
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
        let page = rows(&library, Some(Kind::Film), today(), 1);
        assert_eq!(page[0].about, About::Started);
        for row in &page[1..] {
            for &item in &row.items {
                assert_eq!(library.titles[item].kind, Kind::Film, "{row:?}");
            }
        }
        let page = rows(&library, Some(Kind::Series), today(), 1);
        assert!(page.iter().all(|row| row.about != About::Started));
    }
}
