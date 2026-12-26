//! The window (`cpp/window.h`), and the pictures that it asks for.

use std::io;
use std::path::PathBuf;

use cxx::UniquePtr;
use cxx_qt::Threading;
use hearth_controller::Heard;
use hearth_kit_ui::pictures::{self, Reply};

use crate::bridge::reader::{self, ffi::Reader};
use crate::table::Table;
use hearth_reader_core::gallery;

#[cxx::bridge(namespace = "hearth::reader")]
mod ffi {
    // SAFETY: declared with the header that defines them.
    unsafe extern "C++" {
        include!("hearth-reader/window.h");
        type Reader = crate::bridge::reader::ffi::Reader;
        type Window;
        #[namespace = ""]
        type QQmlEngine = cxx_qt_lib::QQmlEngine;

        /// The reader must outlive the window.
        #[rust_name = "new_window"]
        unsafe fn newWindow(reader: Pin<&mut Reader>) -> UniquePtr<Window>;
        /// What loads the view.
        #[rust_name = "view_engine"]
        fn viewEngine(self: Pin<&mut Window>) -> Pin<&mut QQmlEngine>;
        /// Whether the view is loaded, and shown.
        fn open(self: Pin<&mut Window>) -> bool;
        #[rust_name = "give_memory_back"]
        fn giveMemoryBack();
    }
}

pub use ffi::give_memory_back;

/// A view that waits for a page or a cover.
struct Waiting(Reply);

impl gallery::Reply for Waiting {
    fn is_wanted(&self) -> bool {
        self.0.is_wanted()
    }

    fn finish(self: Box<Self>, width: u32, height: u32, pixels: &[u8]) {
        self.0.finish_pixels(width, height, pixels);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the view cannot be loaded")]
    View,
    #[error("cannot start a thread: {0}")]
    Thread(#[from] io::Error),
}

/// The window over the whole screen, and what it shows, which outlives it: the
/// fields are dropped in order.
pub struct Window {
    _window: UniquePtr<ffi::Window>,
    reader: UniquePtr<Reader>,
}

impl Window {
    /// Only shows the comics of these directories beside those of the server, or
    /// without any, those of the drives.
    pub fn open(table: Table, directories: Vec<PathBuf>) -> Result<Self, Error> {
        let mut reader = reader::new(table);
        let gallery = reader.as_mut().ok_or(Error::View)?.start(directories)?;
        // SAFETY: `Self` drops the reader after the window; on an error, the
        // window, declared last, is dropped first.
        let mut window = unsafe { ffi::new_window(reader.as_mut().ok_or(Error::View)?) };
        // Of the addresses that `gallery::address` makes.
        pictures::provide(
            window.as_mut().ok_or(Error::View)?.view_engine(),
            gallery::PROVIDER,
            // The gallery has a memory of its own.
            0,
            move |address, reply| {
                // A reply that is dropped is one without a picture.
                if let Ok(asked) = address.parse() {
                    gallery.show(asked, Box::new(Waiting(reply)));
                }
            },
        );
        if !window.as_mut().is_some_and(|window| window.open()) {
            return Err(Error::View);
        }
        Ok(Self {
            _window: window,
            reader,
        })
    }

    /// Goes back for the gesture of the system, as [`listener`](Self::listener).
    #[cfg(target_os = "android")]
    pub fn returner(&self) -> Option<Box<dyn Fn() -> bool + Send + Sync>> {
        let reader = self.reader.as_ref()?.qt_thread();
        Some(Box::new(move || {
            reader.queue(Reader::go_back_or_leave).is_ok()
        }))
    }

    /// Takes what is heard from the controllers, from any thread; false once
    /// the window has closed.
    pub fn listener(&self) -> Option<Box<dyn Fn(Heard) -> bool + Send + Sync>> {
        let reader = self.reader.as_ref()?.qt_thread();
        Some(Box::new(move |heard| {
            reader.queue(move |reader| reader.hear(heard)).is_ok()
        }))
    }
}
