//! The window (`cpp/window.h`), and the pictures that it asks for.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{io, thread};

use cxx::{ExternType, UniquePtr, type_id};
use cxx_qt::{CxxQtType, Threading};
use hearth_controller::{Change, Heard};
use hearth_kit::jellyfin::Account;
#[cfg(target_os = "android")]
use hearth_kit_ui::android::Commanded;
use hearth_kit_ui::confirm::Confirm;
use hearth_kit_ui::keyboard::Letters;
use hearth_kit_ui::pictures::{self as shared, Reply};
use hearth_kit_ui::touch;
use tracing::warn;

use crate::bridge::browser::{self, ffi::Browser};
use crate::bridge::linker::{self, ffi::Linker};
use crate::bridge::player::{self, ffi::Player};
use crate::browser::{BrowserRust, Remembered};
use crate::directories::Directories;
use crate::linker::LinkerRust;
use crate::mounts::Gate;
use crate::pictures::{self, Kind, Origin, Picture, SharedOrigins};
use crate::player::{PlayerRust, Shelf};
use crate::settings::Settings;
use crate::source::Source;

/// How many pictures are read at once from the disk, and as many from the server.
const READERS: usize = 6;
/// In bytes: a few pages of posters, and the last backdrops.
const PICTURES_IN_MEMORY: usize = 64 << 20;
/// How often the server is asked again for the pictures that it could not give.
const ASKED_AGAIN_EVERY: Duration = Duration::from_secs(3);

#[cxx::bridge(namespace = "hearth::cinema")]
mod ffi {
    /// As [`crate::thumbnails::Thumbnail`].
    #[derive(Default)]
    struct Thumbnail {
        jpeg: Vec<u8>,
        /// Without a size, it is the whole picture.
        area: Area,
    }

    #[derive(Default)]
    struct Area {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    }

    // SAFETY: declared with the header that defines them; `prepareQt` only
    // sets the graphics API and the numeric locale.
    unsafe extern "C++" {
        include!("hearth-cinema/window.h");
        type Player = crate::bridge::player::ffi::Player;
        type Browser = crate::bridge::browser::ffi::Browser;
        type Linker = crate::bridge::linker::ffi::Linker;
        #[namespace = ""]
        type mpv_handle = super::MpvHandle;
        type Window;
        #[namespace = ""]
        type QQmlEngine = cxx_qt_lib::QQmlEngine;

        /// The player and the film must outlive the window.
        #[rust_name = "new_window"]
        unsafe fn newWindow(
            player: Pin<&mut Player>,
            film: *mut mpv_handle,
            thumbnails: Box<Thumbnails>,
        ) -> UniquePtr<Window>;
        /// The browser and the linker must outlive the window.
        unsafe fn browse(
            self: Pin<&mut Window>,
            browser: Pin<&mut Browser>,
            linker: Pin<&mut Linker>,
        );
        /// What loads the view.
        #[rust_name = "view_engine"]
        fn viewEngine(self: Pin<&mut Window>) -> Pin<&mut QQmlEngine>;
        /// Whether the view is loaded, and shown.
        fn open(self: Pin<&mut Window>) -> bool;
        #[rust_name = "prepare_qt"]
        fn prepareQt();
    }

    extern "Rust" {
        type Thumbnails;
        /// A thumbnail; empty when it is not made. Called from any thread.
        fn at(self: &Thumbnails, index: u32) -> Thumbnail;
    }
}

pub use ffi::prepare_qt;

/// [`libmpv2_sys::mpv_handle`], as cxx knows it.
#[repr(transparent)]
struct MpvHandle(libmpv2_sys::mpv_handle);

// SAFETY: the same type as the `mpv_handle` of <mpv/client.h>, which is only
// used behind a pointer.
unsafe impl ExternType for MpvHandle {
    type Id = type_id!("mpv_handle");
    type Kind = cxx::kind::Opaque;
}

struct Thumbnails(Shelf);

impl Thumbnails {
    fn at(&self, index: u32) -> ffi::Thumbnail {
        // Not held while the file is copied.
        let thumbnails = Arc::clone(&self.0.lock().unwrap_or_else(PoisonError::into_inner));
        usize::try_from(index)
            .ok()
            .and_then(|index| thumbnails.get(index))
            .map(|thumbnail| ffi::Thumbnail {
                jpeg: thumbnail.jpeg.to_vec(),
                area: thumbnail
                    .area
                    .map_or_else(ffi::Area::default, |area| ffi::Area {
                        x: area.x,
                        y: area.y,
                        width: area.width,
                        height: area.height,
                    }),
            })
            .unwrap_or_default()
    }
}

/// What to read, and who waits for it.
type Request<T> = (T, Reply);

/// Reads the pictures on threads of its own, which end with it.
struct Pictures(Sender<Request<String>>);

impl Pictures {
    /// Calls `back` once pictures that were missing can be read.
    fn new(
        kept_in: &Directories,
        from: &SharedOrigins,
        gate: Arc<Gate>,
        back: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let of_server = kept_in.pictures();
        let of_drives = kept_in.pictures_of_drives();
        for directory in [&of_server, &of_drives] {
            match hearth_kit::pictures::clear_unfinished(directory) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    warn!(%error, "unfinished pictures stay on the disk");
                }
                _ => {}
            }
        }
        let (sender, requests) = mpsc::channel::<Request<String>>();
        let requests = Arc::new(Mutex::new(requests));
        let (missed, missing) = mpsc::channel();
        let asker = Maker {
            directory: of_server.clone(),
            gate: None,
            missed: missed.clone(),
        };
        // The next episode is shown while one still plays.
        let still_maker = Maker {
            directory: of_drives.clone(),
            gate: None,
            missed,
        };
        let maker = Maker {
            gate: Some(gate),
            ..still_maker.clone()
        };
        // A server that is slow does not delay what is on the disk.
        let asker = asker.start("server", READERS)?;
        // They take much of the drive, and of the processor.
        let maker = maker.start("frames", 1)?;
        let still_maker = still_maker.start("stills", 1)?;
        let (origins, directory) = (Arc::clone(from), of_server.clone());
        thread::Builder::new()
            .name("missing".into())
            .spawn(move || {
                let read = |picture: &Picture| {
                    let origin = origins
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .of(picture);
                    origin.map(|origin| pictures::read(picture, &origin, Some(&directory)))
                };
                pictures::wait_for_missing(&missing, ASKED_AGAIN_EVERY, read, back);
            })?;
        for _ in 0..READERS {
            let reader = Reader {
                from: Arc::clone(from),
                of_server: of_server.clone(),
                of_drives: of_drives.clone(),
                asker: asker.clone(),
                maker: maker.clone(),
                still_maker: still_maker.clone(),
            };
            let requests = Arc::clone(&requests);
            thread::Builder::new()
                .name("pictures".into())
                .spawn(move || {
                    while let Some((name, reply)) = next(&requests) {
                        reader.read(&name, reply);
                    }
                })?;
        }
        Ok(Self(sender))
    }

    fn read(&self, name: &str, reply: Reply) {
        // The threads last as long as this sender.
        let _ = self.0.send((name.to_owned(), reply));
    }
}

/// Reads the pictures that take a while, from the server or from films.
#[derive(Clone)]
struct Maker {
    /// Where they are kept.
    directory: PathBuf,
    /// They are only made while it is open.
    gate: Option<Arc<Gate>>,
    /// Hears of those that the server could not give.
    missed: Sender<Picture>,
}

type Making = Sender<Request<(Picture, Origin)>>;

impl Maker {
    /// Makes `count` pictures at once, each on a thread of its own.
    fn start(self, name: &str, count: usize) -> io::Result<Making> {
        let (making, requests) = mpsc::channel::<Request<(Picture, Origin)>>();
        let requests = Arc::new(Mutex::new(requests));
        for _ in 0..count {
            let (maker, requests) = (self.clone(), Arc::clone(&requests));
            thread::Builder::new().name(name.into()).spawn(move || {
                while let Some(((picture, origin), reply)) = next(&requests) {
                    maker.make(picture, &origin, reply);
                }
            })?;
        }
        Ok(making)
    }

    fn make(&self, picture: Picture, origin: &Origin, reply: Reply) {
        if let Some(gate) = &self.gate {
            gate.pass();
        }
        if !reply.is_wanted() {
            return;
        }
        // Asked for twice, it was made meanwhile.
        let made = match pictures::kept(&picture, &self.directory) {
            Ok(None) => pictures::read(&picture, origin, Some(&self.directory)),
            kept => kept.map(Option::unwrap_or_default),
        };
        let is_missed = made.as_ref().is_err_and(pictures::Error::is_absence);
        finish(reply, picture.width, made);
        if is_missed {
            // Nobody waits for it once the window has closed.
            let _ = self.missed.send(picture);
        }
    }
}

/// Reads the pictures that are quick to read, and leaves the others to makers.
struct Reader {
    from: SharedOrigins,
    of_server: PathBuf,
    of_drives: PathBuf,
    asker: Making,
    maker: Making,
    still_maker: Making,
}

impl Reader {
    fn read(&self, name: &str, reply: Reply) {
        // After the number of times that the server came back.
        let name = name.split_once('/').map_or(name, |(_, name)| name);
        let picture = match name.parse::<Picture>() {
            Ok(picture) => picture,
            Err(error) => return finish(reply, 0, Err(error)),
        };
        let width = picture.width;
        let from = self.from.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(origin) = from.of(&picture) else {
            return;
        };
        drop(from);
        let directory = match &origin {
            Origin::Server(_) => &self.of_server,
            Origin::Disk(art) if art.is_slow() => &self.of_drives,
            Origin::Disk(_) => {
                return finish(reply, width, pictures::read(&picture, &origin, None));
            }
        };
        match pictures::kept(&picture, directory) {
            Ok(Some(kept)) => finish(reply, width, Ok(kept)),
            Ok(None) => {
                let maker = match (&origin, picture.kind) {
                    (Origin::Server(_), _) => &self.asker,
                    (Origin::Disk(_), Kind::Still) => &self.still_maker,
                    (Origin::Disk(_), _) => &self.maker,
                };
                // Its thread lasts as long as this sender.
                let _ = maker.send(((picture, origin), reply));
            }
            Err(error) => finish(reply, width, Err(error)),
        }
    }
}

/// Gives the file of a picture, to show at most `width` wide.
fn finish(reply: Reply, width: u32, read: Result<Vec<u8>, pictures::Error>) {
    match read {
        Ok(file) => reply.finish_file(&file, width),
        Err(error) => warn!(%error, "a picture is missing"),
    }
}

/// The next picture that is still wanted; `None` once the window has closed.
fn next<T>(requests: &Mutex<Receiver<Request<T>>>) -> Option<Request<T>> {
    let requests = requests.lock().unwrap_or_else(PoisonError::into_inner);
    requests.iter().find(|(_, reply)| reply.is_wanted())
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the view cannot be loaded")]
    View,
    #[error("cannot start a thread: {0}")]
    Thread(#[from] io::Error),
}

/// The window and what it shows, dropped window first.
pub struct Window {
    _window: UniquePtr<ffi::Window>,
    browser: UniquePtr<Browser>,
    _linker: UniquePtr<Linker>,
    player: UniquePtr<Player>,
}

impl Window {
    /// Shows a film over the whole screen, and closes after it.
    pub fn play(player: PlayerRust, film: Source) -> Result<Self, Error> {
        let (mut window, mut player) = new(player)?;
        player.as_mut().ok_or(Error::View)?.play(film);
        open(&mut window)?;
        Ok(Self {
            _window: window,
            browser: UniquePtr::null(),
            _linker: UniquePtr::null(),
            player,
        })
    }

    /// Shows the titles of an account and the films that the viewer chooses, or
    /// links one first when there is none.
    pub fn browse(
        player: PlayerRust,
        account: Option<Account>,
        kept_in: Directories,
        settings: Settings,
        remembered: Remembered,
        letters: Letters,
    ) -> Result<Self, Error> {
        let (mut window, player) = new(player)?;
        let mut linker = linker::new(LinkerRust::new(letters, remembered.companions.clone()));
        let directories = kept_in.clone();
        let state = BrowserRust::new(
            account,
            kept_in,
            settings,
            remembered,
            player.as_ref().ok_or(Error::View)?.qt_thread(),
            linker.as_ref().ok_or(Error::View)?.qt_thread(),
        )?;
        let (pictures_from, gate) = (state.pictures_from(), state.drives_gate());
        let mut browser = browser::new(state);
        let viewer = browser.as_ref().ok_or(Error::View)?.qt_thread();
        let pictures = Pictures::new(&directories, &pictures_from, gate, move || {
            // Nothing to show once the window has closed.
            let _ = viewer.queue(Browser::show_pictures_again);
        })?;
        let shown = window.as_mut().ok_or(Error::View)?;
        // SAFETY: `Self` drops the browser and the linker after the window, its
        // fields being dropped in order; on an error, they are dropped before
        // the window, which then no longer reaches them.
        unsafe {
            shown.browse(
                browser.as_mut().ok_or(Error::View)?,
                linker.as_mut().ok_or(Error::View)?,
            );
        };
        // Of the addresses that `BrowserRust::address` makes.
        shared::provide(
            window.as_mut().ok_or(Error::View)?.view_engine(),
            "picture",
            PICTURES_IN_MEMORY,
            move |name, reply| pictures.read(name, reply),
        );
        let mut pinned = browser.as_mut().ok_or(Error::View)?;
        pinned.as_mut().follow_drives();
        pinned.as_mut().follow_downloads();
        pinned.load();
        open(&mut window)?;
        Ok(Self {
            _window: window,
            browser,
            _linker: linker,
            player,
        })
    }

    /// Lets the viewer choose the button that confirms.
    pub fn set_confirm(&mut self, confirm: Confirm) {
        if let Some(browser) = self.browser.as_mut() {
            browser.rust_mut().set_confirm(confirm);
        }
    }

    /// Takes what is heard from the controllers, from any thread; false once
    /// the window has closed.
    pub fn listener(&self) -> Option<Box<dyn Fn(Heard) -> bool + Send + Sync>> {
        let player = self.player.as_ref()?.qt_thread();
        let browser = self.browser.as_ref().map(|browser| browser.qt_thread());
        Some(Box::new(move |heard| {
            if matches!(heard, Heard::Button(_, Change::Pressed(_))) {
                touch::set_touched(false);
            }
            let heard = match (heard, &browser) {
                (Heard::Hand(hand), _) => player.queue(move |player| player.take_hand(hand)),
                (Heard::Button(device, change), Some(browser)) => {
                    browser.queue(move |browser| browser.handle(device, change))
                }
                (Heard::Button(device, change), None) => {
                    player.queue(move |player| player.handle(device, change))
                }
            };
            heard.is_ok()
        }))
    }

    /// Goes back for the gesture of the system, as [`listener`](Self::listener).
    #[cfg(target_os = "android")]
    pub fn returner(&self) -> Option<Box<dyn Fn() -> bool + Send + Sync>> {
        // A film opened by itself has no browser behind it.
        let Some(browser) = self.browser.as_ref() else {
            let player = self.player.as_ref()?.qt_thread();
            return Some(Box::new(move || player.queue(Player::touch_back).is_ok()));
        };
        let browser = browser.qt_thread();
        Some(Box::new(move || browser.queue(Browser::go_back).is_ok()))
    }

    /// Takes the commands of a remote for the video that plays, as
    /// [`listener`](Self::listener).
    #[cfg(target_os = "android")]
    pub fn commander(&self) -> Option<Commanded> {
        let player = self.player.as_ref()?.qt_thread();
        Some(Box::new(move |command| {
            player.queue(move |player| player.command(command)).is_ok()
        }))
    }
}

fn new(state: PlayerRust) -> Result<(UniquePtr<ffi::Window>, UniquePtr<Player>), Error> {
    let film = state.film().client().cast::<MpvHandle>();
    let thumbnails = Box::new(Thumbnails(Arc::clone(state.shelf())));
    let mut player = player::new(state);
    let pinned = player.as_mut().ok_or(Error::View)?;
    // SAFETY: the player owns the film, and `Window` drops it after the window.
    let window = unsafe { ffi::new_window(pinned, film, thumbnails) };
    Ok((window, player))
}

fn open(window: &mut UniquePtr<ffi::Window>) -> Result<(), Error> {
    if window.as_mut().is_some_and(|window| window.open()) {
        Ok(())
    } else {
        Err(Error::View)
    }
}
