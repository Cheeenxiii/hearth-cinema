//! The window (`cpp/window.h`), and the pictures that it asks for.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::{io, thread};

use cxx::{ExternType, UniquePtr, type_id};
use cxx_qt::Threading;
use tracing::warn;

use crate::account::Account;
use crate::bridge::browser::{self, ffi::Browser};
use crate::bridge::linker::{self, ffi::Linker};
use crate::bridge::player::{self, ffi::Player};
use crate::browser::{BrowserRust, pictures_in};
use crate::controller::Heard;
use crate::files::Directories;
use crate::jellyfin::Server;
use crate::notes::Notes;
use crate::pictures::{self, Origin, Picture};
use crate::player::{PlayerRust, Shelf};
use crate::preferences::Kept;
use crate::settings::Settings;
use crate::source::{Choices, Source};

/// How many pictures are read at once.
const READERS: usize = 6;

#[cxx::bridge(namespace = "hearth::cinema")]
mod ffi {
    // SAFETY: declared with the header that defines them; `prepareQt` only
    // sets the graphics API and the numeric locale, and `installTranslation`
    // gives the application a translator, whose data lasts as long as the
    // program.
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

        type Reply;
        /// Whether the view still waits for the picture.
        fn wanted(self: &Reply) -> bool;
        /// Gives the file of the picture, empty when there is none.
        fn finish(self: Pin<&mut Reply>, file: &[u8]);
    }

    extern "Rust" {
        type Thumbnails;
        /// The JPEG file of a thumbnail; empty when it is not made. Called
        /// from any thread.
        fn jpeg(self: &Thumbnails, index: u32) -> Vec<u8>;

        type Pictures;
        /// Reads a picture on another thread. Called from any thread.
        fn read(self: &Pictures, name: &str, reply: UniquePtr<Reply>);
    }
}

pub use ffi::{install_translation, languages, prepare_qt};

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
    fn jpeg(&self, index: u32) -> Vec<u8> {
        let shelf = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        usize::try_from(index)
            .ok()
            .and_then(|index| shelf.get(index))
            .map(|jpeg| jpeg.to_vec())
            .unwrap_or_default()
    }
}

/// A picture to read, and who waits for it.
type Request = (String, UniquePtr<ffi::Reply>);

/// Reads the pictures on threads of its own, which end with it.
struct Pictures(Sender<Request>);

impl Pictures {
    fn new(directory: PathBuf, from: &Origin) -> io::Result<Self> {
        match pictures::clear_unfinished(&directory) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                warn!(%error, "unfinished pictures stay on the disk");
            }
            _ => {}
        }
        let (sender, requests) = mpsc::channel();
        let requests = Arc::new(Mutex::new(requests));
        for _ in 0..READERS {
            let requests = Arc::clone(&requests);
            let (directory, from) = (directory.clone(), Arc::clone(from));
            thread::Builder::new()
                .name("pictures".into())
                .spawn(move || {
                    while let Some((name, mut reply)) = next(&requests) {
                        let from = from.lock().unwrap_or_else(PoisonError::into_inner).clone();
                        let file = from.map(|server| picture(&name, &directory, &server));
                        if let Some(reply) = reply.as_mut() {
                            reply.finish(&file.unwrap_or_default());
                        }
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

/// The file of a picture; empty when it is missing.
fn picture(name: &str, directory: &Path, server: &Server) -> Vec<u8> {
    // After the number of times that the server came back.
    let name = name.split_once('/').map_or(name, |(_, name)| name);
    name.parse::<Picture>()
        .and_then(|picture| pictures::read(&picture, directory, server))
        .unwrap_or_else(|error| {
            warn!(%error, "a picture is missing");
            Vec::new()
        })
}

/// The next picture that is still wanted; `None` once the window has closed.
fn next(requests: &Mutex<Receiver<Request>>) -> Option<Request> {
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
        choices: Option<Choices>,
        preferences: Option<Notes<Kept>>,
    ) -> Result<Self, Error> {
        let (mut window, player) = new(player)?;
        let mut linker = linker::new();
        let directory = pictures_in(&kept_in.cache);
        let state = BrowserRust::new(
            account,
            kept_in,
            settings,
            choices,
            preferences,
            player.as_ref().ok_or(Error::View)?.qt_thread(),
            linker.as_ref().ok_or(Error::View)?.qt_thread(),
        )?;
        let pictures = Pictures::new(directory, &state.pictures_from())?;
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
        browser.as_mut().ok_or(Error::View)?.load();
        open(&mut window)?;
        Ok(Self {
            _window: window,
            browser,
            _linker: linker,
            player,
        })
    }

    /// Takes what is heard from the controllers, from any thread; false once
    /// the window has closed.
    pub fn listener(&self) -> Option<Box<dyn Fn(Heard) -> bool + Send>> {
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
