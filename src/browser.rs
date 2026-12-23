//! The state of the `Browser` QObject: the pages of titles, read from the disk
//! at once and then from the server.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::{Duration, Instant};
use std::{io, thread};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QMap, QMapPair_QString_QVariant, QString, QVariant, QVariantValue};
use jiff::{Timestamp, Zoned};
use tracing::{error, warn};

use crate::account::Account;
use crate::bridge::browser::ffi::{About as ViewAbout, Browser, Page as ViewPage};
use crate::bridge::player::ffi::{Button as ViewButton, Player};
use crate::browse::{Browse, Page, Wish};
use crate::buttons::{Button, Device};
use crate::controller::Change;
use crate::files;
use crate::home::{About, Row};
use crate::jellyfin;
use crate::library::{self, Episode, Library, Started, Title};
use crate::pictures::{self, Kind};
use crate::source::Source;

const MINUTE: f64 = 60.0;

/// What QML reads as an object.
type Described = QMap<QMapPair_QString_QVariant>;

pub struct BrowserRust {
    account: Account,
    browse: Browse,
    /// Boxed, or the state could not be changed once pinned.
    player: Box<CxxQtThread<Player>>,
    /// Where the library is kept, and its pictures.
    cache: PathBuf,
    playing: bool,
    failed: bool,
    offline: bool,
    edition: i32,
    started: Instant,
}

impl BrowserRust {
    pub fn new(account: Account, cache: PathBuf, player: CxxQtThread<Player>) -> Self {
        Self {
            account,
            browse: Browse::default(),
            player: Box::new(player),
            cache,
            playing: false,
            failed: false,
            offline: false,
            edition: 0,
            started: Instant::now(),
        }
    }

    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn library_file(&self) -> PathBuf {
        self.cache.join("library.json")
    }

    fn show(&mut self, library: Library) {
        let (day, seed) = today(&self.account.session.viewer);
        self.browse.show(library, day, seed);
    }

    fn row_at(&self, row: i32) -> Option<&Row> {
        self.browse.rows().get(usize::try_from(row).ok()?)
    }

    fn item(&self, row: i32, column: i32) -> Option<usize> {
        let items = &self.row_at(row)?.items;
        items.get(usize::try_from(column).ok()?).copied()
    }

    /// What is under way, in the row of [`About::Started`].
    fn started(&self, column: i32) -> Option<&Started> {
        let row = self
            .browse
            .rows()
            .iter()
            .find(|row| row.about == About::Started)?;
        let item = *row.items.get(usize::try_from(column).ok()?)?;
        self.browse.library().started.get(item)
    }

    fn title(&self, row: i32, column: i32) -> Option<&Title> {
        if self.row_at(row)?.about == About::Started {
            self.titled(&self.started(column)?.title)
        } else {
            self.browse.library().titles.get(self.item(row, column)?)
        }
    }

    fn titled(&self, id: &str) -> Option<&Title> {
        let mut titles = self.browse.library().titles.iter();
        titles.find(|title| title.id == id)
    }

    /// The title that the player shows.
    fn name_of(&self, started: &Started) -> String {
        let name = self.titled(&started.title).map(|title| &title.name);
        let Some(episode) = &started.episode else {
            return name.cloned().unwrap_or_default();
        };
        let place = episode
            .place()
            .map(|(season, number)| format!("S{season} E{number}"));
        [name, place.as_ref(), Some(&episode.name)]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// When the day started here, and a number of its own for each viewer.
fn today(viewer: &str) -> (Timestamp, u64) {
    let now = Zoned::now();
    let day = now.start_of_day().unwrap_or(now).timestamp();
    let mut hasher = DefaultHasher::new();
    (viewer, day.as_second()).hash(&mut hasher);
    (day, hasher.finish())
}

impl Browser {
    pub fn page(&self) -> ViewPage {
        match self.rust().browse.page() {
            Page::Home => ViewPage::Home,
            Page::Films => ViewPage::Films,
            Page::Series => ViewPage::Series,
        }
    }

    pub fn menu(&self) -> i32 {
        self.rust().browse.menu().map_or(-1, |page| page as i32)
    }

    pub fn row(&self) -> i32 {
        number(self.rust().browse.row())
    }

    pub fn column(&self) -> i32 {
        self.column_of(self.row())
    }

    pub fn ticking(&self) -> bool {
        self.rust().browse.ticking() && !self.playing()
    }

    pub fn playing(&self) -> bool {
        self.rust().playing
    }

    pub fn failed(&self) -> bool {
        self.rust().failed
    }

    pub fn offline(&self) -> bool {
        self.rust().offline
    }

    pub fn edition(&self) -> i32 {
        self.rust().edition
    }

    pub fn row_count(&self) -> i32 {
        number(self.rust().browse.rows().len())
    }

    pub fn row_at(&self, row: i32) -> Described {
        let state = self.rust();
        let mut described = Described::default();
        let Some(row) = state.row_at(row) else {
            return described;
        };
        put(&mut described, "about", &about(&row.about).repr);
        put(&mut described, "count", &number(row.items.len()));
        let subject = match &row.about {
            About::Genre(genre) => Some(genre),
            About::Like(id) => state.titled(id).map(|title| &title.name),
            _ => None,
        };
        put_text(&mut described, "subject", subject);
        described
    }

    pub fn column_of(&self, row: i32) -> i32 {
        usize::try_from(row).map_or(0, |row| number(self.rust().browse.column(row)))
    }

    pub fn title_at(&self, row: i32, column: i32) -> Described {
        let mut described = Described::default();
        let Some(title) = self.rust().title(row, column) else {
            return described;
        };
        put_text(&mut described, "name", Some(&title.name));
        put_text(&mut described, "synopsis", Some(&title.synopsis));
        put_text(&mut described, "genre", title.genres.first());
        if let Some(year) = title.year {
            put(&mut described, "year", &i32::from(year));
        }
        if let (library::Kind::Film, Some(length)) = (title.kind, title.length) {
            put(&mut described, "minutes", &minutes(length));
        }
        let pictures = &title.pictures;
        for (name, kind, version) in [
            ("poster", Kind::Poster, &pictures.poster),
            ("backdrop", Kind::Backdrop, &pictures.backdrop),
            ("logo", Kind::Logo, &pictures.logo),
        ] {
            let address = version.as_ref().map(|it| address(kind, &title.id, it));
            put_text(&mut described, name, address.as_ref());
        }
        described
    }

    pub fn started_at(&self, column: i32) -> Described {
        let mut described = Described::default();
        let state = self.rust();
        let Some(started) = state.started(column) else {
            return described;
        };
        let still = match started.episode.as_ref().and_then(|it| it.still.as_ref()) {
            Some(still) => Some(address(Kind::Still, &started.video, still)),
            None => state.titled(&started.title).and_then(|title| {
                let version = title.pictures.backdrop.as_ref()?;
                Some(address(Kind::Backdrop, &title.id, version))
            }),
        };
        put_text(&mut described, "still", still.as_ref());
        if let Some((season, number)) = started.episode.as_ref().and_then(Episode::place) {
            put(&mut described, "season", &season);
            put(&mut described, "episode", &number);
        }
        if let Some(length) = started.length.filter(|length| *length > 0.0) {
            let progress = (started.position / length).clamp(0.0, 1.0);
            put(&mut described, "progress", &progress);
            let left = minutes(length - started.position);
            put(&mut described, "minutesLeft", &left);
        }
        described
    }

    pub fn press(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = button.meaning() {
            self.handle(Device::Keyboard, Change::Pressed(button));
        }
    }

    pub fn release(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = button.meaning() {
            self.handle(Device::Keyboard, Change::Released(button));
        }
    }

    pub fn handle(mut self: Pin<&mut Self>, device: Device, change: Change) {
        if self.playing() {
            // The player lasts as long as the window.
            let _ = self
                .rust()
                .player
                .queue(move |player| player.handle(device, change));
            if matches!(change, Change::Pressed(_)) {
                return;
            }
            // The button that opened the film is up again here too.
        }
        if self.failed() {
            match change {
                Change::Pressed(Button::Confirm) => self.load(),
                Change::Pressed(Button::Back) => self.left(),
                _ => {}
            }
            return;
        }
        let now = self.rust().now();
        let page = self.page();
        let browse = &mut self.as_mut().rust_mut().browse;
        let wish = match change {
            Change::Pressed(button) => browse.press(device, button, now),
            Change::Released(button) => browse.release(device, button, now),
        };
        self.as_mut().changed();
        if self.page() != page {
            self.as_mut().renew();
        }
        match wish {
            Some(Wish::Leave) => self.left(),
            Some(Wish::GoOn(started)) => self.go_on(started),
            Some(Wish::Open(_)) | None => {}
        }
    }

    pub fn tick(mut self: Pin<&mut Self>) {
        let now = self.rust().now();
        let before = (self.menu(), self.row(), self.column());
        self.as_mut().rust_mut().browse.tick(now);
        if (self.menu(), self.row(), self.column()) != before {
            self.changed();
        }
    }

    fn go_on(mut self: Pin<&mut Self>, started: usize) {
        let viewer = self.qt_thread();
        let mut state = self.as_mut().rust_mut();
        let Some(started) = state.browse.library().started.get(started) else {
            return;
        };
        let source = Source::video(
            state.account.server(),
            state.account.session.clone(),
            started.video.clone(),
            state.name_of(started),
            started.position,
            move || {
                // Nothing to show once the window has closed.
                let _ = viewer.queue(|browser| browser.refresh());
            },
        );
        // The player lasts as long as the window.
        let _ = state.player.queue(move |player| player.play(source));
        state.playing = true;
        self.changed();
    }

    pub fn come_back(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().playing = false;
        self.changed();
    }

    /// Reads the library, from the disk and then from the server.
    pub fn load(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().failed = false;
        self.as_mut().changed();
        let kept = files::read(&self.rust().library_file()).unwrap_or_else(|error| {
            warn!(%error, "the library kept is lost");
            None
        });
        if let Some(library) = kept {
            self.as_mut().show(library);
        }
        self.refresh();
    }

    /// Reads the library again from the server.
    fn refresh(self: Pin<&mut Self>) {
        let state = self.rust();
        let (account, file) = (state.account.clone(), state.library_file());
        let pictures = pictures_in(&state.cache);
        let viewer = self.qt_thread();
        thread::spawn(move || {
            let read = account.server().library(&account.session);
            if let Ok(library) = &read {
                keep(library, &file, &pictures);
            }
            // Nothing to show once the window has closed.
            let _ = viewer.queue(move |browser| browser.receive(read));
        });
    }

    fn show(mut self: Pin<&mut Self>, library: Library) {
        self.as_mut().rust_mut().show(library);
        self.as_mut().changed();
        self.renew();
    }

    fn renew(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().edition += 1;
        self.edition_changed();
    }

    fn receive(mut self: Pin<&mut Self>, read: jellyfin::Result<Library>) {
        match read {
            Ok(library) => {
                self.as_mut().rust_mut().offline = false;
                self.show(library);
            }
            Err(error) => {
                error!(%error, "cannot read the library");
                let mut state = self.as_mut().rust_mut();
                state.offline = true;
                state.failed = state.edition == 0;
                self.changed();
            }
        }
    }
}

/// Where the pictures of a library are kept.
pub fn pictures_in(cache: &Path) -> PathBuf {
    cache.join("pictures")
}

/// Keeps what the home needs when the server is off.
fn keep(library: &Library, file: &Path, directory: &Path) {
    let kept = files::keep(file, library).and_then(|()| match pictures::tidy(directory, library) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        tidied => tidied,
    });
    if let Err(error) = kept {
        warn!(%error, "the library is not kept");
    }
}

fn about(about: &About) -> ViewAbout {
    match about {
        About::Started => ViewAbout::Started,
        About::New => ViewAbout::New,
        About::Like(_) => ViewAbout::Like,
        About::Genre(_) => ViewAbout::Genre,
        About::ShortFilms => ViewAbout::ShortFilms,
        About::NeverWatched => ViewAbout::NeverWatched,
        About::WatchedLongAgo => ViewAbout::WatchedLongAgo,
        About::AllFilms => ViewAbout::AllFilms,
        About::AllSeries => ViewAbout::AllSeries,
    }
}

fn put(described: &mut Described, name: &str, value: &impl QVariantValue) {
    described.insert(name.into(), QVariant::from(value));
}

fn put_text(described: &mut Described, name: &str, text: Option<&String>) {
    if let Some(text) = text {
        put(described, name, &QString::from(text));
    }
}

/// Where the view finds a picture, once its width is added.
fn address(kind: Kind, of: &str, version: &str) -> String {
    format!("image://picture/{}-", pictures::prefix(kind, of, version))
}

fn minutes(seconds: f64) -> i32 {
    (seconds / MINUTE).ceil().max(1.0) as i32
}

fn number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
