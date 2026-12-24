//! The window (`cpp/window.h`), and the pictures that it asks for.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::{io, thread};

use cxx::{ExternType, UniquePtr, type_id};
use cxx_qt::{CxxQtType, Threading};
use hearth_controller::Heard;
use hearth_kit::jellyfin::account::Account;
use tracing::warn;

use crate::bridge::browser::{self, ffi::Browser};
use crate::bridge::linker::{self, ffi::Linker};
use crate::bridge::player::{self, ffi::Player};
use crate::browser::{BrowserRust, Remembered};
use crate::confirm::Confirm;
use crate::directories::Directories;
use crate::keyboard::Letters;
use crate::linker::LinkerRust;
use crate::mounts::Gate;
use crate::pictures::{self, Kind, Origin, Picture, SharedOrigins};
#[cfg(target_os = "android")]
use crate::playback::Command;
use crate::player::{PlayerRust, Shelf};
use crate::settings::Settings;
use crate::source::Source;

/// How many pictures are read at once, without those made from films.
const READERS: usize = 6;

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
    // sets the graphics API and the numeric locale, and `installTranslation`
    // and `installTypeface` give the application a translator and a typeface,
    // whose data lasts as long as the program.
    unsafe extern "C++" {
        include!("hearth-cinema/window.h");
        type Player = crate::bridge::player::ffi::Player;
        type Browser = crate::bridge::browser::ffi::Browser;
        type Linker = crate::bridge::linker::ffi::Linker;
        #[namespace = ""]
        type mpv_handle = super::MpvHandle;
        type Window;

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
            pictures: Box<Pictures>,
        );
        /// Whether the view is loaded, and shown.
        fn open(self: Pin<&mut Window>) -> bool;
        #[rust_name = "prepare_qt"]
        fn prepareQt();
        /// Those that the system prefers, the first the best, as BCP 47 writes
        /// them.
        fn languages() -> Vec<String>;
        #[rust_name = "install_translation"]
        fn installTranslation(translation: &'static [u8]);
        #[rust_name = "install_typeface"]
        fn installTypeface(typeface: &'static [u8]);

        type Reply;
        /// Whether the view still waits for the picture.
        fn wanted(self: &Reply) -> bool;
        /// Gives the file of the picture, empty when there is none, to show at
        /// most `width` wide.
        fn finish(self: Pin<&mut Reply>, file: &[u8], width: u32);
    }

    extern "Rust" {
        type Thumbnails;
        /// A thumbnail; empty when it is not made. Called from any thread.
        fn at(self: &Thumbnails, index: u32) -> Thumbnail;

        type Pictures;
        /// Reads a picture on another thread. Called from any thread.
        fn read(self: &Pictures, name: &str, reply: UniquePtr<Reply>);
    }
}

pub use ffi::{install_translation, install_typeface, languages, prepare_qt};

/// [`libmpv2_sys::mpv_handle`], as cxx knows it.
#[repr(transparent)]
struct MpvHandle(libmpv2_sys::mpv_handle);

// SAFETY: the same type as the `mpv_handle` of <mpv/client.h>, which is only
// used behind a pointer.
unsafe impl ExternType for MpvHandle {
    type Id = type_id!("mpv_handle");
    type Kind = cxx::kind::Opaque;
}

// SAFETY: it only holds a QPromise, which any one thread may fulfil.
unsafe impl Send for ffi::Reply {}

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
type Request<T> = (T, UniquePtr<ffi::Reply>);

/// Reads the pictures on threads of its own, which end with it.
struct Pictures(Sender<Request<String>>);

impl Pictures {
    fn new(kept_in: &Directories, from: &SharedOrigins, gate: Arc<Gate>) -> io::Result<Self> {
        let of_server = kept_in.pictures();
        let of_drives = kept_in.pictures_of_drives();
        for directory in [&of_server, &of_drives] {
            match pictures::clear_unfinished(directory) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    warn!(%error, "unfinished pictures stay on the disk");
                }
                _ => {}
            }
        }
        let (sender, requests) = mpsc::channel::<Request<String>>();
        let requests = Arc::new(Mutex::new(requests));
        let maker = make("frames", of_drives.clone(), Some(gate))?;
        // The next episode is shown while one still plays.
        let still_maker = make("stills", of_drives.clone(), None)?;
        for _ in 0..READERS {
            let reader = Reader {
                from: Arc::clone(from),
                of_server: of_server.clone(),
                of_drives: of_drives.clone(),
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

    fn read(&self, name: &str, reply: UniquePtr<ffi::Reply>) {
        // The threads last as long as this sender.
        let _ = self.0.send((name.to_owned(), reply));
    }
}

type Maker = Sender<Request<(Picture, Origin)>>;

/// Makes pictures from films on a thread of its own, one at a time: they take
/// much of the drive, and of the processor. They are only made while `gate` is
/// open, and kept in `directory`.
fn make(name: &str, directory: PathBuf, gate: Option<Arc<Gate>>) -> io::Result<Maker> {
    let (maker, requests) = mpsc::channel::<Request<(Picture, Origin)>>();
    let requests = Mutex::new(requests);
    thread::Builder::new().name(name.into()).spawn(move || {
        while let Some(((picture, origin), reply)) = next(&requests) {
            if let Some(gate) = &gate {
                gate.pass();
            }
            if !reply.as_ref().is_some_and(ffi::Reply::wanted) {
                continue;
            }
            // Asked for twice, it was made meanwhile.
            let made = match pictures::kept(&picture, &directory) {
                Ok(None) => pictures::read(&picture, &origin, Some(&directory)),
                kept => kept.map(Option::unwrap_or_default),
            };
            finish(reply, picture.width, made);
        }
    })?;
    Ok(maker)
}

/// Reads the pictures that are quick to read, and leaves the others to `maker`.
struct Reader {
    from: SharedOrigins,
    of_server: PathBuf,
    of_drives: PathBuf,
    maker: Maker,
    still_maker: Maker,
}

impl Reader {
    fn read(&self, name: &str, reply: UniquePtr<ffi::Reply>) {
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
            Ok(None) if matches!(origin, Origin::Disk(_)) => {
                let maker = match picture.kind {
                    Kind::Still => &self.still_maker,
                    _ => &self.maker,
                };
                // Its thread lasts as long as this sender.
                let _ = maker.send(((picture, origin), reply));
            }
            Ok(None) => {
                let read = pictures::read(&picture, &origin, Some(directory));
                finish(reply, width, read);
            }
            Err(error) => finish(reply, width, Err(error)),
        }
    }
}

/// Gives the file of a picture, to show at most `width` wide, or nothing when it
/// is missing.
fn finish(mut reply: UniquePtr<ffi::Reply>, width: u32, read: Result<Vec<u8>, pictures::Error>) {
    let file = read.unwrap_or_else(|error| {
        warn!(%error, "a picture is missing");
        Vec::new()
    });
    if let Some(reply) = reply.as_mut() {
        reply.finish(&file, width);
    }
}

/// The next picture that is still wanted; `None` once the window has closed.
fn next<T>(requests: &Mutex<Receiver<Request<T>>>) -> Option<Request<T>> {
    let requests = requests.lock().unwrap_or_else(PoisonError::into_inner);
    requests
        .iter()
        .find(|(_, reply)| reply.as_ref().is_some_and(ffi::Reply::wanted))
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
        let pictures = Pictures::new(&directories, &state.pictures_from(), state.drives_gate())?;
        let mut browser = browser::new(state);
        let shown = window.as_mut().ok_or(Error::View)?;
        // SAFETY: `Self` drops the browser and the linker after the window, its
        // fields being dropped in order; on an error, they are dropped before
        // the window, which then no longer reaches them.
        unsafe {
            shown.browse(
                browser.as_mut().ok_or(Error::View)?,
                linker.as_mut().ok_or(Error::View)?,
                Box::new(pictures),
            );
        };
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

    /// Takes the commands of a remote for the video that plays, as
    /// [`listener`](Self::listener).
    #[cfg(target_os = "android")]
    pub fn commander(&self) -> Option<Box<dyn Fn(Command) -> bool + Send + Sync>> {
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
