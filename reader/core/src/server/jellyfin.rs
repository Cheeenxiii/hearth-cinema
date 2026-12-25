//! Jellyfin (<https://api.jellyfin.org>), whose libraries of books hold comics
//! too. It has folders and books, no series: the folder of a book is its series
//! here, and a book right under its library is one by itself. It only gives the
//! whole file of a book, whose pages are counted once it is open.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hearth_kit::http;
use hearth_kit::jellyfin::{Account, Application, Server, Session};
use jiff::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use ureq::http::Response;
use ureq::http::header::{AUTHORIZATION, HeaderName};
use ureq::{Body, RequestBuilder};
use uuid::Uuid;

use super::file::{Ask, Files};
use super::{Error, LARGEST_ANSWER, NAME, Result, Site, answered, bytes};
use crate::archive::{self, Source};
use crate::naming::{self, Name};
use crate::novel::PAGES;
use crate::shelf::{
    self, Book, Category, CategoryKind, Cover, Details, Inside, Key, Pages, Part, Progress, Series,
    Shelf, ShelfId,
};

const APPLICATION: Application = Application {
    name: NAME,
    version: env!("CARGO_PKG_VERSION"),
};
/// How many series a row of the home screen shows at most.
const ROW: usize = 20;
/// How many books or series are asked for at once.
const PART: usize = 200;
/// How many parts of the last books are looked at for a row: a series may come
/// with many at once.
const MOST_PARTS: usize = 10;
/// How many are asked for at once by their ids, for the length of the address.
const MOST_IDS: usize = 100;
/// The server tells times in ten-millionths of a second, and gives a page the
/// length of a millisecond. A novel has that of a thousand of them.
const PAGE: u64 = 10_000;
/// Those who made a comic, as opposed to those who are in it.
const MAKERS: [&str; 6] = [
    "Author",
    "Writer",
    "Penciller",
    "Illustrator",
    "Artist",
    "Creator",
];
/// As wide as a cover is ever drawn.
const WIDEST_COVER: &str = "600";

impl From<http::Error> for Error {
    fn from(error: http::Error) -> Self {
        match error {
            http::Error::Unreachable(error) => Self::Unreachable(error),
            http::Error::Untrusted(error) => Self::Untrusted(error),
            http::Error::Refused | http::Error::Forbidden => Self::Refused,
            http::Error::Starting => Self::Failed(ureq::Error::StatusCode(503)),
            http::Error::Missing => Self::Failed(ureq::Error::StatusCode(404)),
            http::Error::AnotherServer => Self::Unknown,
            http::Error::Failed(error) => Self::Failed(error),
        }
    }
}

pub(super) fn answers(site: &Site) -> Result<Option<String>> {
    // Nobody signs in yet.
    match Server::at(APPLICATION, &site.address, "") {
        Ok(server) => Ok(Some(server.address().to_owned())),
        Err(
            error @ (http::Error::Unreachable(_)
            | http::Error::Untrusted(_)
            | http::Error::Starting),
        ) => Err(error.into()),
        Err(_) => Ok(None),
    }
}

pub(super) fn sign_in(site: &Site, name: &str, password: &str) -> Result<Account> {
    let device = Uuid::new_v4().to_string();
    let server = Server::new(APPLICATION, &site.address, &device);
    let session = server.sign_in(name, password)?;
    Ok(Account::new(&server, session))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Listed {
    items: Vec<Item>,
    #[serde(default)]
    total_record_count: usize,
}

impl Listed {
    /// Whether there are more after these, which start there.
    fn has_more(&self, start: usize) -> bool {
        !self.items.is_empty() && start + self.items.len() < self.total_record_count
    }
}

/// A library, a folder, a book or a genre.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(rename = "Type")]
    kind: String,
    collection_type: Option<String>,
    parent_id: Option<String>,
    path: Option<String>,
    index_number: Option<u32>,
    run_time_ticks: Option<u64>,
    overview: Option<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    people: Vec<Person>,
    user_data: Option<UserData>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Person {
    #[serde(default)]
    name: String,
    #[serde(rename = "Type")]
    kind: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UserData {
    #[serde(default)]
    playback_position_ticks: u64,
    #[serde(default)]
    played: bool,
    unplayed_item_count: Option<usize>,
    last_played_date: Option<Timestamp>,
}

impl Item {
    fn is_folder(&self) -> bool {
        self.kind == "Folder"
    }

    /// Whether it is a book that can be read, as far as its file tells.
    fn is_book(&self) -> bool {
        let path = self.path.as_deref();
        self.kind == "Book" && path.is_none_or(|path| archive::is_book(Path::new(path)))
    }

    fn is_novel(&self) -> bool {
        let path = self.path.as_deref();
        path.is_some_and(|path| archive::is_novel(Path::new(path)))
    }

    /// Its place among those of its folder.
    fn file(&self) -> &str {
        self.path.as_deref().unwrap_or(&self.name)
    }

    fn progress(&self) -> Progress {
        let Some(read) = &self.user_data else {
            return Progress::default();
        };
        Progress {
            page: usize::try_from(read.playback_position_ticks / PAGE).unwrap_or_default(),
            finished: read.played,
            at: read.last_played_date,
            spot: None,
        }
    }
}

/// The server, for the one who is signed in. Its calls block.
#[derive(Clone)]
struct Client {
    server: Server,
    session: Session,
}

impl Client {
    fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T> {
        let query = [query, &[("userId", self.session.viewer.as_str())]].concat();
        Ok(self.server.get(path, &query, Some(&self.session))?)
    }

    fn items(&self, query: &[(&str, &str)]) -> Result<Listed> {
        // The pictures are asked for by the id of what they show.
        let query = [
            query,
            &[
                ("fields", "Path,ParentId,Genres,People,Overview"),
                ("enableImages", "false"),
            ],
        ];
        self.get("Items", &query.concat())
    }

    fn these(&self, ids: &BTreeSet<&str>) -> Result<Vec<Item>> {
        let ids: Vec<&str> = ids.iter().copied().collect();
        let mut found = Vec::new();
        for ids in ids.chunks(MOST_IDS) {
            found.extend(self.items(&[("ids", &ids.join(","))])?.items);
        }
        Ok(found)
    }

    /// The folders among these that are in a library: that of the library itself
    /// is under what is no folder.
    fn within_libraries(&self, mut items: Vec<Item>) -> Result<Vec<Item>> {
        items.retain(Item::is_folder);
        let above = items.iter().filter_map(|it| it.parent_id.as_deref());
        let mut above = self.these(&above.collect())?;
        above.retain(Item::is_folder);
        items.retain(|it| {
            above
                .iter()
                .any(|above| Some(&above.id) == it.parent_id.as_ref())
        });
        Ok(items)
    }

    fn signed<B>(&self, request: RequestBuilder<B>) -> RequestBuilder<B> {
        let authorization = self.server.authorization(Some(&self.session));
        request
            .header(AUTHORIZATION, authorization)
            .query("userId", &self.session.viewer)
    }

    fn file(
        &self,
        book: &str,
        within: Duration,
        headers: &[(HeaderName, String)],
    ) -> Result<Response<Body>> {
        let url = self.server.url(&format!("Items/{book}/Download"));
        let mut request = self.signed(self.server.agent().get(url));
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let request = request.config().timeout_global(Some(within)).build();
        answered(request.call())
    }

    fn cover(&self, id: &str) -> Result<Vec<u8>> {
        let url = self.server.url(&format!("Items/{id}/Images/Primary"));
        let request = self.signed(self.server.agent().get(url));
        let answer = answered(request.query("maxWidth", WIDEST_COVER).call())?;
        bytes(answer, LARGEST_ANSWER)
    }
}

pub struct Jellyfin {
    client: Client,
    shelf: ShelfId,
    files: Files,
    /// How many pages the books have that were opened.
    lengths: Mutex<HashMap<String, usize>>,
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds the series that are not there yet.
fn add(series: &mut Vec<Series>, others: impl IntoIterator<Item = Series>) {
    for other in others {
        if series.iter().all(|it| it.key != other.key) {
            series.push(other);
        }
    }
}

impl Jellyfin {
    pub(super) fn new(account: &Account, shelf: ShelfId) -> Self {
        Self {
            client: Client {
                server: account.server(APPLICATION),
                session: account.session.clone(),
            },
            shelf,
            files: Files::new(),
            lengths: Mutex::default(),
        }
    }

    fn key(&self, id: &str) -> Key {
        Key {
            shelf: self.shelf,
            id: id.to_owned(),
        }
    }

    /// A folder, or a book by itself.
    fn series(&self, item: &Item) -> Series {
        let read = item.user_data.as_ref();
        let unread = if item.is_folder() {
            read.and_then(|read| read.unplayed_item_count)
        } else {
            Some(usize::from(!read.is_some_and(|read| read.played)))
        };
        Series {
            key: self.key(&item.id),
            title: item.name.clone(),
            unread,
        }
    }

    /// The series of these books, once each, in the same order.
    fn series_of(&self, books: &[Item]) -> Result<Vec<Series>> {
        let books: Vec<&Item> = books.iter().filter(|book| book.is_book()).collect();
        let folders = books.iter().filter_map(|book| book.parent_id.as_deref());
        let folders = self.client.these(&folders.collect())?;
        let folders = self.client.within_libraries(folders)?;
        let folders = folders.iter().map(|it| (it.id.as_str(), it));
        let folders: HashMap<&str, &Item> = folders.collect();
        let mut seen = HashSet::new();
        let series = books.into_iter().map(|book| {
            let folder = book.parent_id.as_deref().and_then(|id| folders.get(id));
            folder.copied().unwrap_or(book)
        });
        let series = series.filter(|it| seen.insert(it.id.clone()));
        Ok(series.map(|it| self.series(it)).collect())
    }

    fn book(&self, series: &Series, item: &Item) -> Book {
        // What tells about the book is counted among its pages until it is open.
        let told = item.run_time_ticks.unwrap_or_default() / PAGE;
        let known = lock(&self.lengths).get(&item.id).copied();
        let number = item.index_number.map(|number| number.to_string());
        Book {
            key: self.key(&item.id),
            series: series.key.clone(),
            series_title: series.title.clone(),
            name: Name::told(&item.name, &series.title, &number.unwrap_or_default()),
            is_novel: item.is_novel(),
            pages: if item.is_novel() {
                PAGES
            } else {
                known.unwrap_or(usize::try_from(told).unwrap_or_default())
            },
            progress: item.progress(),
        }
    }

    fn describe(&self, item: &Item, mut books: Vec<Item>) -> Details {
        books.retain(Item::is_book);
        books.sort_by(|a, b| naming::order(a.file(), b.file()));
        let all = || std::iter::once(item).chain(&books);
        let people = all().flat_map(|it| &it.people);
        let makers = people.filter(|it| {
            let kind = it.kind.as_deref();
            kind.is_some_and(|kind| MAKERS.contains(&kind))
        });
        let summary = all().find_map(|it| it.overview.clone().filter(|it| !it.is_empty()));
        let series = self.series(item);
        Details {
            authors: shelf::once_each(makers.map(|it| it.name.clone())),
            genres: shelf::once_each(all().flat_map(|it| it.genres.iter().cloned())),
            summary: summary.unwrap_or_default(),
            // Only the file of a book tells.
            flow: None,
            books: books.iter().map(|it| self.book(&series, it)).collect(),
            series,
        }
    }

    /// How the file of a book is asked for.
    fn ask(&self, book: &str) -> Ask {
        let (client, book) = (self.client.clone(), book.to_owned());
        Box::new(move |within, headers| client.file(&book, within, headers))
    }

    fn item(&self, id: &str) -> shelf::Result<Item> {
        let found = self.client.these(&BTreeSet::from([id]))?;
        found.into_iter().next().ok_or(shelf::Error::Gone)
    }

    /// A folder with what is in it, or a book by itself.
    fn inside(&self, id: &str) -> shelf::Result<(Item, Vec<Item>)> {
        let item = self.item(id)?;
        let inside = if item.is_folder() {
            self.client.items(&[("parentId", id)])?.items
        } else {
            vec![item.clone()]
        };
        Ok((item, inside))
    }

    /// A part of the books that are anywhere in a category, and whether there are
    /// more.
    fn books(
        &self,
        category: Option<&Category>,
        part: usize,
        query: &[(&str, &str)],
    ) -> Result<(Vec<Item>, bool)> {
        let start = part * PART;
        let (start_index, limit) = (start.to_string(), PART.to_string());
        let whole = [
            ("recursive", "true"),
            ("includeItemTypes", "Book"),
            ("startIndex", &start_index),
            ("limit", &limit),
        ];
        let mut query = [query, &whole].concat();
        if let Some(category) = category {
            let field = match category.kind {
                CategoryKind::Library => "parentId",
                CategoryKind::Genre => "genreIds",
            };
            query.push((field, &category.id));
        }
        let listed = self.client.items(&query)?;
        let more = listed.has_more(start);
        Ok((listed.items, more))
    }

    /// What is right under a library, or a folder of one.
    fn list(&self, library: &str, part: usize) -> Result<Part> {
        let start = part * PART;
        let listed = self.client.items(&[
            ("parentId", library),
            ("sortBy", "SortName"),
            ("startIndex", &start.to_string()),
            ("limit", &PART.to_string()),
        ])?;
        let items = listed.items.iter();
        Ok(Part {
            more: listed.has_more(start),
            series: items
                .filter(|it| it.is_folder() || it.is_book())
                .map(|it| self.series(it))
                .collect(),
        })
    }
}

impl Shelf for Jellyfin {
    fn libraries(&self) -> shelf::Result<Vec<Category>> {
        let listed: Listed = self.client.get("UserViews", &[])?;
        let libraries = listed.items.into_iter();
        Ok(libraries
            .filter(|it| it.collection_type.as_deref() == Some("books"))
            .map(|it| Category {
                kind: CategoryKind::Library,
                id: it.id,
                name: it.name,
            })
            .collect())
    }

    fn genres(&self) -> shelf::Result<Vec<Category>> {
        let query = [("includeItemTypes", "Book"), ("enableImages", "false")];
        let listed: Listed = self.client.get("Genres", &query)?;
        let genres = listed.items.into_iter().map(|it| Category {
            kind: CategoryKind::Genre,
            id: it.id,
            name: it.name,
        });
        Ok(genres.collect())
    }

    fn started(&self) -> shelf::Result<Vec<Book>> {
        let mut books = Vec::new();
        for filter in ["IsResumable", "IsPlayed"] {
            let query = [
                ("filters", filter),
                ("sortBy", "DatePlayed"),
                ("sortOrder", "Descending"),
            ];
            books.extend(self.books(None, 0, &query)?.0);
        }
        books.sort_by_key(|book| std::cmp::Reverse(book.progress().at));
        let series = self.series_of(&books)?.into_iter().take(ROW);
        let all: shelf::Result<Vec<_>> = series.map(|it| self.details(&it.key.id)).collect();
        Ok(shelf::started(all?))
    }

    fn latest(&self, category: Option<&Category>) -> shelf::Result<Part> {
        let query = [("sortBy", "DateCreated"), ("sortOrder", "Descending")];
        let mut latest = Part {
            series: Vec::new(),
            more: true,
        };
        for part in 0..MOST_PARTS {
            let (books, more) = self.books(category, part, &query)?;
            add(&mut latest.series, self.series_of(&books)?);
            latest.more = more;
            if !more || latest.series.len() > ROW {
                break;
            }
        }
        latest.more |= latest.series.len() > ROW;
        latest.series.truncate(ROW);
        Ok(latest)
    }

    fn all(&self, category: Option<&Category>, part: usize) -> shelf::Result<Part> {
        let mut all = Part {
            series: Vec::new(),
            more: false,
        };
        match category {
            Some(it) if it.kind == CategoryKind::Library => all = self.list(&it.id, part)?,
            // Its books are spread over the folders: only all of them tell the
            // order of these.
            Some(genre) if part == 0 => {
                let query = [("sortBy", "SortName")];
                for part in 0.. {
                    let (books, more) = self.books(Some(genre), part, &query)?;
                    add(&mut all.series, self.series_of(&books)?);
                    if !more {
                        break;
                    }
                }
                all.series.sort_by(|a, b| naming::order(&a.title, &b.title));
            }
            Some(_) => return Err(shelf::Error::Gone),
            None => {
                for library in self.libraries()? {
                    let listed = self.list(&library.id, part)?;
                    all.series.extend(listed.series);
                    all.more |= listed.more;
                }
            }
        }
        Ok(all)
    }

    fn search(&self, words: &str) -> shelf::Result<Vec<Series>> {
        let mut found = Vec::new();
        for library in self.libraries()? {
            let folders = self.client.items(&[
                ("parentId", &library.id),
                ("recursive", "true"),
                ("includeItemTypes", "Folder"),
                ("searchTerm", words),
                ("limit", &PART.to_string()),
            ])?;
            let folders = self.client.within_libraries(folders.items)?;
            add(&mut found, folders.iter().map(|it| self.series(it)));
            let (books, _) = self.books(Some(&library), 0, &[("searchTerm", words)])?;
            add(&mut found, self.series_of(&books)?);
        }
        Ok(found)
    }

    fn details(&self, id: &str) -> shelf::Result<Details> {
        let (item, inside) = self.inside(id)?;
        Ok(self.describe(&item, inside))
    }

    fn open(&self, id: &str) -> shelf::Result<Inside> {
        let (item, inside) = self.inside(id)?;
        Ok(if inside.iter().any(Item::is_folder) {
            Inside::Series(item.name)
        } else {
            Inside::Books(self.describe(&item, inside))
        })
    }

    fn pages(&self, book: &str) -> shelf::Result<Pages> {
        let pages = self.files.pages(book, self.ask(book))?;
        lock(&self.lengths).insert(book.to_owned(), pages.sizes.len());
        Ok(pages)
    }

    fn page(&self, book: &str, index: usize) -> shelf::Result<Vec<u8>> {
        self.files.page(book, self.ask(book), index)
    }

    fn novel(&self, book: &str) -> shelf::Result<Box<dyn Source>> {
        self.files.novel(book, self.ask(book))
    }

    fn cover(&self, of: &Cover) -> shelf::Result<Vec<u8>> {
        let (Cover::Series(id) | Cover::Book(id)) = of;
        match (self.client.cover(id), of) {
            // A folder has none until the server looks at it a second time.
            (Err(Error::Failed(ureq::Error::StatusCode(404))), Cover::Series(id)) => {
                let first = self.client.items(&[
                    ("parentId", id),
                    ("recursive", "true"),
                    ("includeItemTypes", "Book"),
                    ("sortBy", "SortName"),
                    ("limit", "1"),
                ])?;
                let book = first.items.first().ok_or(shelf::Error::Gone)?;
                Ok(self.client.cover(&book.id)?)
            }
            (cover, _) => Ok(cover?),
        }
    }

    fn mark(&self, book: &str, progress: Progress) -> shelf::Result<()> {
        let Client { server, .. } = &self.client;
        let agent = server.agent();
        let played = server.url(&format!("UserPlayedItems/{book}"));
        let at = progress.at.unwrap_or_else(Timestamp::now).to_string();
        let done = if progress == Progress::default() {
            self.client.signed(agent.delete(played)).call()
        } else if progress.finished {
            let request = self.client.signed(agent.post(played));
            request.query("datePlayed", at).send_empty()
        } else {
            let url = server.url(&format!("UserItems/{book}/UserData"));
            self.client.signed(agent.post(url)).send_json(json!({
                "PlaybackPositionTicks": progress.page as u64 * PAGE,
                "Played": false,
                "LastPlayedDate": at,
            }))
        };
        answered(done)?;
        Ok(())
    }

    fn hold(&self, book: &str) {
        self.files.hold(book);
    }

    fn close(&self, book: &str) {
        self.files.close(book);
    }

    fn retire(&self) {
        self.files.retire();
    }
}
