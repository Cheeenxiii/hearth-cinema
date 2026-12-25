//! Komga (<https://komga.org/docs/openapi/komga-api>), 1.20 or later, which has
//! keys that stand for a password.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::{Value, json};
use ureq::http::header::AUTHORIZATION;

use url::Url;
use uuid::Uuid;

use super::file::Files;
use super::{Error, NAME, Result, Site, answered, probe, read};
use crate::archive::Source;
use crate::naming::Name;
use crate::novel::PAGES;
use crate::shelf::{
    self, Book, Category, CategoryKind, Cover, Details, Flow, Key, Pages, Part, Progress, Series,
    Shelf, ShelfId, Size, Spot,
};

/// How many books or series a row of the home screen shows at most.
const ROW: &str = "20";
/// How many series are read at once from a library.
const PART: &str = "200";

pub(super) fn answers(site: &Site) -> Result<Option<String>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Claim {
        #[serde(rename = "isClaimed")]
        _is_claimed: bool,
    }
    let answer = probe(site, "api/v1/claim")?;
    let claim = answer.filter(|(_, answer)| serde_json::from_slice::<Claim>(answer).is_ok());
    Ok(claim.map(|(address, _)| address))
}

/// The key made for this console.
pub(super) fn sign_in(site: &Site, name: &str, password: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct Made {
        key: String,
    }
    let credentials = STANDARD.encode(format!("{name}:{password}"));
    // The server refuses a second key with the same comment.
    let comment = format!("{NAME} {}", Timestamp::now().strftime("%Y-%m-%d %H:%M:%S"));
    let answer = site
        .agent
        .post(site.url("api/v2/users/me/api-keys"))
        .header(AUTHORIZATION, format!("Basic {credentials}"))
        .send_json(json!({ "comment": comment }));
    match answer {
        Err(ureq::Error::StatusCode(404 | 405)) => Err(Error::TooOld),
        answer => Ok(read::<Made>(answered(answer)?)?.key),
    }
}

pub struct Komga {
    site: Site,
    shelf: ShelfId,
    files: Files,
    /// What the novels are made of, by their ids.
    parts: Mutex<HashMap<String, Arc<Vec<PartOf>>>>,
    /// Tells the places of this device from those of the others.
    device: String,
}

#[derive(Deserialize)]
struct Listed<T> {
    content: Vec<T>,
    last: bool,
}

#[derive(Deserialize)]
struct LibraryDto {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeriesDto {
    id: String,
    books_count: usize,
    books_read_count: usize,
    metadata: SeriesMetadata,
    books_metadata: BooksMetadata,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeriesMetadata {
    title: String,
    summary: String,
    reading_direction: String,
    genres: Vec<String>,
}

#[derive(Deserialize)]
struct BooksMetadata {
    authors: Vec<Author>,
    summary: String,
}

#[derive(Deserialize)]
struct Author {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookDto {
    id: String,
    series_id: String,
    series_title: String,
    media: Media,
    metadata: BookMetadata,
    read_progress: Option<ReadProgress>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Media {
    status: String,
    media_profile: String,
    pages_count: usize,
    #[serde(default)]
    epub_divina_compatible: bool,
}

#[derive(Deserialize)]
struct BookMetadata {
    title: String,
    number: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadProgress {
    /// From 1.
    page: usize,
    completed: bool,
    read_date: Option<Timestamp>,
}

/// The places of a novel that the server knows, one for each kilobyte or so.
#[derive(Deserialize)]
struct Positions {
    positions: Vec<Locator>,
}

/// A part of a novel.
struct PartOf {
    href: String,
    /// How far its last place is: the server refuses those after it.
    end: f64,
}

/// Where the reader is in a novel.
#[derive(Deserialize)]
struct Progression {
    modified: Timestamp,
    device: Device,
    locator: Locator,
}

#[derive(Deserialize)]
struct Device {
    id: String,
}

#[derive(Deserialize)]
struct Locator {
    href: Option<String>,
    locations: Option<Locations>,
}

#[derive(Deserialize)]
struct Locations {
    progression: Option<f64>,
}

#[derive(Deserialize)]
struct PageDto {
    width: Option<u32>,
    height: Option<u32>,
}

impl BookDto {
    /// Whether the server could open it.
    fn is_readable(&self) -> bool {
        self.media.status == "READY" && self.media.pages_count > 0
    }

    fn is_novel(&self) -> bool {
        self.media.media_profile == "EPUB" && !self.media.epub_divina_compatible
    }
}

impl Komga {
    pub(super) fn new(site: Site, key: &str, shelf: ShelfId) -> Self {
        Self {
            // The key was made for this device.
            device: Uuid::new_v5(&Uuid::NAMESPACE_OID, key.as_bytes()).to_string(),
            site,
            shelf,
            files: Files::new(),
            parts: Mutex::default(),
        }
    }

    fn key(&self, id: String) -> Key {
        Key {
            shelf: self.shelf,
            id,
        }
    }

    fn series(&self, series: SeriesDto) -> Series {
        Series {
            key: self.key(series.id),
            title: series.metadata.title,
            unread: Some(series.books_count.saturating_sub(series.books_read_count)),
        }
    }

    fn book(&self, book: BookDto) -> Book {
        let name = Name::told(
            &book.metadata.title,
            &book.series_title,
            &book.metadata.number,
        );
        let is_novel = book.is_novel();
        let count = book.media.pages_count;
        let page = |read: &ReadProgress| {
            if is_novel {
                // Its first pages are none yet for the server.
                (read.page.saturating_mul(PAGES - 1) / count).clamp(1, PAGES - 1)
            } else {
                read.page.saturating_sub(1)
            }
        };
        let progress = book.read_progress.map(|read| Progress {
            page: page(&read),
            finished: read.completed,
            at: read.read_date,
            spot: None,
        });
        Book {
            key: self.key(book.id),
            series: self.key(book.series_id),
            series_title: book.series_title,
            name,
            is_novel,
            pages: if is_novel { PAGES } else { count },
            progress: progress.unwrap_or_default(),
        }
    }

    fn books(&self, listed: Listed<BookDto>) -> Vec<Book> {
        let books = listed.content.into_iter();
        books
            .filter(BookDto::is_readable)
            .map(|book| self.book(book))
            .collect()
    }

    /// All that a novel lists, in order.
    fn parts(&self, novel: &str) -> Result<Arc<Vec<PartOf>>> {
        if let Some(parts) = self.known_parts().get(novel) {
            return Ok(Arc::clone(parts));
        }
        let path = format!("api/v1/books/{novel}/positions");
        let known: Positions = self.site.get(&path, &[])?;
        let mut parts: Vec<PartOf> = Vec::new();
        for Locator { href, locations } in known.positions {
            let Some(href) = href.as_deref().and_then(address) else {
                continue;
            };
            let end = locations.and_then(|it| it.progression).unwrap_or_default();
            match parts.last_mut() {
                Some(part) if part.href == href => part.end = part.end.max(end),
                _ => parts.push(PartOf { href, end }),
            }
        }
        let parts = Arc::new(parts);
        self.known_parts()
            .insert(novel.to_owned(), Arc::clone(&parts));
        Ok(parts)
    }

    fn known_parts(&self) -> MutexGuard<'_, HashMap<String, Arc<Vec<PartOf>>>> {
        self.parts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_novel(&self, book: &str) -> Result<bool> {
        let book: BookDto = self.site.get(&format!("api/v1/books/{book}"), &[])?;
        Ok(book.is_novel())
    }

    fn progression(&self, novel: &str) -> Result<Option<Progression>> {
        let path = format!("api/v1/books/{novel}/progression");
        let answer = self.site.ask(&path, &[])?;
        if answer.status() == 204 {
            return Ok(None);
        }
        read(answer).map(Some)
    }

    /// Tells the place in a novel, which is finished for the server at its end.
    fn mark_novel(&self, novel: &str, progress: Progress) -> shelf::Result<()> {
        let parts = self.parts(novel)?;
        let (part, share) = match progress.spot {
            Some(spot) if !progress.finished => {
                let part = usize::try_from(spot.part).ok();
                (part.and_then(|part| parts.get(part)), spot.share())
            }
            _ => (parts.last(), 1.0),
        };
        let part = part.ok_or(shelf::Error::Gone)?;
        let tell = |at: Timestamp| {
            let place = json!({
                "modified": at,
                "device": { "id": self.device, "name": NAME },
                "locator": {
                    "href": part.href,
                    "type": "application/xhtml+xml",
                    "locations": { "progression": share.min(part.end) },
                },
            });
            let url = self.site.url(&format!("api/v1/books/{novel}/progression"));
            self.site.signed(self.site.agent.put(url)).send_json(place)
        };
        let mut told = tell(progress.at.unwrap_or_else(Timestamp::now));
        if matches!(told, Err(ureq::Error::StatusCode(409))) {
            // It knows a later place: the reader went on elsewhere, or the clock
            // of this device was set back.
            match self.progression(novel)? {
                Some(known) if known.device.id == self.device => {
                    let later = known.modified.saturating_add(SignedDuration::from_secs(1));
                    told = tell(later.map_err(io::Error::other)?);
                }
                _ => return Ok(()),
            }
        }
        answered(told)?;
        Ok(())
    }

    fn list_series(&self, query: &[(&str, &str)], search: &Value) -> Result<Part> {
        let listed = self.site.post("api/v1/series/list", query, search)?;
        Ok(self.part(listed))
    }

    fn part(&self, listed: Listed<SeriesDto>) -> Part {
        Part {
            more: !listed.last && !listed.content.is_empty(),
            series: listed
                .content
                .into_iter()
                .map(|it| self.series(it))
                .collect(),
        }
    }
}

/// The address of a file in a book, from its name.
fn address(name: &str) -> Option<String> {
    let mut url = Url::parse("book:///").ok()?;
    url.path_segments_mut().ok()?.extend(name.split('/'));
    Some(url.path().trim_start_matches('/').to_owned())
}

/// The same as [`address`], from one that another application may have told.
fn encoded(href: &str) -> Option<String> {
    let url = Url::parse("book:///").ok()?.join(href).ok()?;
    Some(url.path().trim_start_matches('/').to_owned())
}

fn is(field: &str, value: &str) -> Value {
    json!({ field: { "operator": "is", "value": value } })
}

/// What leaves the series of a category alone.
fn within(category: Option<&Category>) -> Value {
    let Some(category) = category else {
        return json!({});
    };
    let field = match category.kind {
        CategoryKind::Library => "libraryId",
        CategoryKind::Genre => "genre",
    };
    json!({ "condition": is(field, &category.id) })
}

/// The server keeps the genres in small letters.
fn named(genre: &str) -> String {
    let mut letters = genre.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

fn flow(direction: &str) -> Option<Flow> {
    match direction {
        "LEFT_TO_RIGHT" => Some(Flow::LeftToRight),
        "RIGHT_TO_LEFT" => Some(Flow::RightToLeft),
        "VERTICAL" | "WEBTOON" => Some(Flow::Down),
        _ => None,
    }
}

impl Shelf for Komga {
    fn libraries(&self) -> shelf::Result<Vec<Category>> {
        let libraries: Vec<LibraryDto> = self.site.get("api/v1/libraries", &[])?;
        let libraries = libraries.into_iter();
        Ok(libraries
            .map(|LibraryDto { id, name }| Category {
                kind: CategoryKind::Library,
                id,
                name,
            })
            .collect())
    }

    fn genres(&self) -> shelf::Result<Vec<Category>> {
        let genres: Vec<String> = self.site.get("api/v1/genres", &[])?;
        let genres = genres.into_iter().map(|id| Category {
            kind: CategoryKind::Genre,
            name: named(&id),
            id,
        });
        Ok(genres.collect())
    }

    fn started(&self) -> shelf::Result<Vec<Book>> {
        let started = self.site.post(
            "api/v1/books/list",
            &[("size", ROW), ("sort", "readProgress.readDate,desc")],
            &json!({ "condition": is("readStatus", "IN_PROGRESS") }),
        )?;
        let mut books = self.books(started);
        books.extend(self.books(self.site.get("api/v1/books/ondeck", &[("size", ROW)])?));
        Ok(books)
    }

    fn latest(&self, category: Option<&Category>) -> shelf::Result<Part> {
        let query = [("size", ROW), ("sort", "lastModified,desc")];
        Ok(self.list_series(&query, &within(category))?)
    }

    fn all(&self, category: Option<&Category>, part: usize) -> shelf::Result<Part> {
        let query = [
            ("size", PART),
            ("page", &*part.to_string()),
            ("sort", "metadata.titleSort,asc"),
        ];
        Ok(self.list_series(&query, &within(category))?)
    }

    fn search(&self, words: &str) -> shelf::Result<Vec<Series>> {
        let search = json!({ "fullTextSearch": words });
        Ok(self.list_series(&[("size", PART)], &search)?.series)
    }

    fn details(&self, id: &str) -> shelf::Result<Details> {
        let series: SeriesDto = self.site.get(&format!("api/v1/series/{id}"), &[])?;
        let listed = self.site.post(
            "api/v1/books/list",
            &[("unpaged", "true"), ("sort", "metadata.numberSort,asc")],
            &json!({ "condition": is("seriesId", id) }),
        )?;
        let authors = series.books_metadata.authors.iter();
        let summary = if series.metadata.summary.is_empty() {
            series.books_metadata.summary.clone()
        } else {
            series.metadata.summary.clone()
        };
        Ok(Details {
            authors: shelf::once_each(authors.map(|author| author.name.clone())),
            summary,
            genres: series.metadata.genres.iter().map(|it| named(it)).collect(),
            flow: flow(&series.metadata.reading_direction),
            series: self.series(series),
            books: self.books(listed),
        })
    }

    fn pages(&self, book: &str) -> shelf::Result<Pages> {
        let path = format!("api/v1/books/{book}/pages");
        let pages: Vec<PageDto> = self.site.get(&path, &[])?;
        let size = |page: PageDto| Size::new(page.width?, page.height?);
        Ok(Pages {
            sizes: pages.into_iter().map(size).collect(),
            flow: None,
            version: None,
        })
    }

    fn page(&self, book: &str, index: usize) -> shelf::Result<Vec<u8>> {
        let path = format!("api/v1/books/{book}/pages/{}", index + 1);
        Ok(self.site.picture(&path, &[])?)
    }

    fn novel(&self, book: &str) -> shelf::Result<Box<dyn Source>> {
        let file = self.site.file(format!("api/v1/books/{book}/file"));
        self.files.novel(book, file)
    }

    fn spot(&self, novel: &str) -> shelf::Result<Option<Spot>> {
        let Some(Progression { locator, .. }) = self.progression(novel)? else {
            return Ok(None);
        };
        // There is none in a novel that was marked as read.
        let Some(href) = locator.href.as_deref().and_then(encoded) else {
            return Ok(None);
        };
        let parts = self.parts(novel)?;
        let part = parts.iter().position(|part| part.href == href);
        let share = locator.locations.and_then(|it| it.progression);
        Ok(part
            .and_then(|part| u32::try_from(part).ok())
            .map(|part| Spot::at(part, share.unwrap_or_default())))
    }

    fn keeps(&self, place: Progress, told: Progress) -> bool {
        // It is told when each place was left, and says so. A novel is finished
        // for it a little before its end.
        let times = place.at.zip(told.at);
        times.is_some_and(|(left, told)| {
            left.duration_since(told).abs() < SignedDuration::from_secs(1)
        })
    }

    fn cover(&self, of: &Cover) -> shelf::Result<Vec<u8>> {
        let path = match of {
            Cover::Series(id) => format!("api/v1/series/{id}/thumbnail"),
            Cover::Book(id) => format!("api/v1/books/{id}/thumbnail"),
        };
        Ok(self.site.picture(&path, &[])?)
    }

    fn mark(&self, book: &str, progress: Progress) -> shelf::Result<()> {
        // What is marked as read otherwise would not be known as told from here.
        if progress.spot.is_some() || progress.finished && self.is_novel(book)? {
            return self.mark_novel(book, progress);
        }
        let path = format!("api/v1/books/{book}/read-progress");
        let url = self.site.url(&path);
        let done = if progress == Progress::default() {
            self.site.signed(self.site.agent.delete(url)).call()
        } else {
            let read = json!({ "page": progress.page + 1, "completed": progress.finished });
            self.site.signed(self.site.agent.patch(url)).send_json(read)
        };
        answered(done)?;
        Ok(())
    }

    fn hold(&self, book: &str) {
        // Another file may have taken its place.
        self.known_parts().remove(book);
        self.files.hold(book);
    }

    fn close(&self, book: &str) {
        self.files.close(book);
    }

    fn retire(&self) {
        self.files.retire();
    }
}
