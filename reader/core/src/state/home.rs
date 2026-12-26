//! The home screen: what the shelves brought, by rows, and where the focus is.

use std::collections::HashMap;
use std::ops::Range;

use super::{DRIVES, HomeRows, Request};
use crate::copies::Copied;
use crate::server;
use crate::shelf::{self, Book, Category, Details, Key, Part, Series, ShelfId};

/// Where they are among the entries of the menu.
const SEARCH: usize = 1;
const HOME: usize = 2;

/// An entry of the menu, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Top {
    Settings,
    Search,
    /// The rows of this screen.
    Home,
    /// All that a shelf has, or a library of a server.
    Category(ShelfId, Option<Category>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Started(Vec<Book>),
    /// The series of the server that have books on this device.
    Copies(Vec<Series>),
    /// The last series of a category, or of the drives, which have none.
    Latest(ShelfId, Option<Category>, Part),
    /// Something for the reader to do, in place of what is not there.
    Notice(Notice),
}

impl Row {
    pub fn len(&self) -> usize {
        match self {
            Self::Started(books) => books.len(),
            Self::Copies(series) => series.len(),
            // When there are more, the last card opens them all.
            Self::Latest(.., part) => part.series.len() + usize::from(part.more),
            Self::Notice(_) => 1,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn series(&self) -> &[Series] {
        match self {
            Self::Copies(series) => series,
            Self::Latest(.., part) => &part.series,
            Self::Started(_) | Self::Notice(_) => &[],
        }
    }

    fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Latest(a, of, _), Self::Latest(b, from, _)) => (a, of) == (b, from),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// Where the reader led the focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Led {
    /// It is still on the first row.
    #[default]
    Nowhere,
    Rows,
    Top,
}

/// What a shelf told of a series.
#[derive(Debug, Default)]
pub struct Told {
    /// `None` while nothing is known.
    pub(super) about: Option<About>,
    /// It was asked since the home screen was loaded: it is not asked again until
    /// the next time.
    pub(super) is_asked: bool,
}

/// What the home screen tells of a series, once the focus rests on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub authors: Vec<String>,
    pub genres: Vec<String>,
    pub summary: String,
    /// How many there are.
    pub books: usize,
}

impl From<Details> for About {
    fn from(details: Details) -> Self {
        Self {
            authors: details.authors,
            genres: details.genres,
            summary: details.summary,
            books: details.books.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// There is nothing to read: a server can be linked.
    Link,
    /// The server does not answer: it can be tried again.
    Unreachable,
    /// The server does not know the reader any more.
    SignInAgain,
    /// It failed otherwise.
    Failed,
}

#[derive(Debug, Default)]
pub struct Home {
    /// What each shelf brought.
    pub(super) brought: HashMap<ShelfId, HomeRows>,
    /// The series of some genres of the server.
    pub(super) genres: Vec<(Category, Part)>,
    /// What the genres were asked last.
    pub(super) genres_asked: Request,
    pub(super) trouble: Option<Notice>,
    /// What is on this device of the books of the server.
    pub(super) copied: Copied,
    /// The shelves that have not answered yet, and what they were asked last.
    pub(super) awaited: HashMap<ShelfId, Request>,
    /// By series.
    pub(super) told: HashMap<Key, Told>,
    pub rows: Vec<Row>,
    /// `None` while the top has the focus.
    pub row: Option<usize>,
    /// The row that the focus comes back to from the top.
    pub(super) back: usize,
    pub(super) led: Led,
    pub tops: Vec<Top>,
    pub top: usize,
    /// Where the focus is in each row, or comes back to.
    pub columns: Vec<usize>,
    /// Changes with what the menu and the rows hold, and not with the focus.
    pub edition: i32,
}

impl Home {
    /// Makes the rows of the home screen, and leaves the focus on the same one.
    pub(super) fn arrange(&mut self, shelves: &[ShelfId]) {
        self.edition = self.edition.wrapping_add(1);
        self.arrange_top(shelves);
        let of = |shelf: &ShelfId| self.brought.get(shelf);
        let mut started: Vec<Book> = shelves
            .iter()
            .flat_map(|shelf| match of(shelf) {
                Some(rows) if self.trouble.is_none() || *shelf == DRIVES => rows.started.clone(),
                // The server does not say: only what is here can be read.
                _ if *shelf != DRIVES => self.copied.started.clone(),
                _ => Vec::new(),
            })
            .collect();
        // Those that were never opened stay after the others, in their order.
        started.sort_by_key(|book| std::cmp::Reverse(book.progress.at));
        let mut rows = vec![Row::Started(started)];
        // What was just plugged in comes first.
        for shelf in shelves.iter().rev() {
            if *shelf != DRIVES {
                rows.push(Row::Copies(self.copied.series.clone()));
            }
            let latest = of(shelf).into_iter().flat_map(|rows| rows.latest.clone());
            rows.extend(latest.map(|(category, part)| Row::Latest(*shelf, category, part)));
            if *shelf != DRIVES {
                let genres = self.genres.iter().cloned();
                rows.extend(genres.map(|(genre, part)| Row::Latest(*shelf, Some(genre), part)));
            }
        }
        rows.retain(|row| !row.is_empty());
        if let Some(trouble) = self.trouble {
            rows.push(Row::Notice(trouble));
        } else if rows.is_empty() && self.awaited.is_empty() {
            rows.push(Row::Notice(Notice::Link));
        }

        let before = std::mem::replace(&mut self.rows, rows);
        let columns = std::mem::take(&mut self.columns);
        let find = |row: &Row| before.iter().position(|it| it.is_like(row));
        self.columns = self
            .rows
            .iter()
            .map(|row| {
                let index = find(row);
                let column = index.and_then(|index| columns.get(index).copied());
                let column = column.unwrap_or_default();
                // The focus stays on its series, whatever comes around it. A row
                // where the reader never went starts with what is new.
                let is_reached = |index: &usize| column > 0 || self.row == Some(*index);
                let held = index.filter(is_reached);
                let held = held.and_then(|index| before[index].series().get(column));
                let same = held.and_then(|held| {
                    let mut series = row.series().iter();
                    series.position(|series| series.key == held.key)
                });
                same.unwrap_or(column).min(row.len() - 1)
            })
            .collect();
        let place = match before.get(self.place()) {
            Some(row) if self.led != Led::Nowhere => {
                let same = self.rows.iter().position(|it| it.is_like(row));
                same.unwrap_or(self.place().min(self.rows.len().saturating_sub(1)))
            }
            // They were all gone for a while, or the reader never went there.
            _ => 0,
        };
        let is_on_top = self.row.is_none() && self.led == Led::Top;
        self.row = (!is_on_top && !self.rows.is_empty()).then_some(place);
        self.back = place;
    }

    /// The row that has the focus, or that it comes back to.
    pub fn place(&self) -> usize {
        self.row.unwrap_or(self.back)
    }

    /// Gives the focus to an entry of the menu.
    pub(super) fn go_to_top(&mut self, top: usize) {
        self.back = self.place();
        (self.led, self.row, self.top) = (Led::Top, None, top);
    }

    fn arrange_top(&mut self, shelves: &[ShelfId]) {
        let mut tops = vec![Top::Settings, Top::Search, Top::Home];
        for shelf in shelves.iter().rev() {
            let latest = self
                .brought
                .get(shelf)
                .into_iter()
                .flat_map(|it| &it.latest);
            let filled = latest.filter(|(_, part)| part.more || !part.series.is_empty());
            tops.extend(filled.map(|(category, _)| Top::Category(*shelf, category.clone())));
        }
        let before = std::mem::replace(&mut self.tops, tops);
        let same = before.get(self.top);
        let same = same.and_then(|top| self.tops.iter().position(|it| it == top));
        self.top = same.unwrap_or(HOME);
    }

    /// The entries of the menu that go left and right with this one. In an
    /// upright window, the pages are at the bottom.
    pub(super) fn beside(&self, top: usize, upright: bool) -> Range<usize> {
        let count = self.tops.len();
        let foot = if upright { HOME } else { count };
        if top < foot { 0..foot } else { foot..count }
    }

    /// Goes to the entry of the page that is open, or to that of the home once it
    /// is gone.
    pub(super) fn go_to_entry(&mut self, entry: Option<usize>) {
        self.go_to_top(entry.unwrap_or(HOME));
    }

    /// What is over the pages in an upright window.
    pub(super) fn go_to_search(&mut self) {
        self.go_to_top(SEARCH);
    }

    /// Goes from the menu to the row that had the focus. False when there is none.
    pub(super) fn go_to_rows(&mut self) -> bool {
        if self.rows.is_empty() {
            return false;
        }
        (self.led, self.row) = (Led::Rows, Some(self.back));
        true
    }

    /// Opens the page of the menu: goes to its rows, once they are there.
    pub(super) fn open_page(&mut self) {
        if !self.go_to_rows() {
            self.led = Led::Nowhere;
        }
    }

    /// Goes to the first row, wherever the focus is.
    pub(super) fn go_to_start(&mut self) {
        self.back = 0;
        self.open_page();
    }

    /// What the home screen tells about: where the focus is among the rows, or
    /// comes back to.
    pub fn featured(&self) -> Option<Featured<'_>> {
        let row = self.place();
        let column = *self.columns.get(row)?;
        match self.rows.get(row)? {
            Row::Started(books) => books.get(column).map(Featured::Book),
            Row::Copies(series) => series.get(column).map(Featured::Series),
            Row::Latest(.., part) => part.series.get(column).map(Featured::Series),
            Row::Notice(_) => None,
        }
    }

    pub fn about(&self, series: &Key) -> Option<&About> {
        self.told.get(series)?.about.as_ref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Featured<'a> {
    Book(&'a Book),
    Series(&'a Series),
}

impl Featured<'_> {
    pub fn series(&self) -> &Key {
        match self {
            Self::Book(book) => &book.series,
            Self::Series(series) => &series.key,
        }
    }
}

pub(super) fn notice(error: &shelf::Error) -> Notice {
    match error {
        shelf::Error::Server(server::Error::Unreachable(_)) => Notice::Unreachable,
        shelf::Error::Server(server::Error::Refused) => Notice::SignInAgain,
        _ => Notice::Failed,
    }
}
