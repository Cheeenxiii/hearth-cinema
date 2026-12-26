//! The window (`cpp/window.h`), and the covers that it asks for.

use std::path::PathBuf;
#[cfg(target_os = "android")]
use std::sync::Arc;

use anyhow::Context;
use cxx::UniquePtr;
use cxx_qt::Threading;
use hearth_controller::Heard;
use hearth_kit_ui::pictures::{self, Reply};

use crate::bridge::music::{self, ffi::Music};
use crate::covers;
use crate::sources::Place;
use crate::stage::Stage;

/// In bytes: a few pages of covers.
const COVERS_IN_MEMORY: usize = 32 << 20;

#[cxx::bridge(namespace = "hearth::music")]
mod ffi {
    // SAFETY: declared with the header that defines them.
    unsafe extern "C++" {
        include!("hearth-music/window.h");
        type Music = crate::bridge::music::ffi::Music;
        type Window;
        #[namespace = ""]
        type QQmlEngine = cxx_qt_lib::QQmlEngine;

        /// The music must outlive the window.
        #[rust_name = "new_window"]
        unsafe fn newWindow(music: Pin<&mut Music>) -> UniquePtr<Window>;
        /// What loads the view.
        #[rust_name = "view_engine"]
        fn viewEngine(self: Pin<&mut Window>) -> Pin<&mut QQmlEngine>;
        /// Whether the view is loaded, and shown.
        fn open(self: Pin<&mut Window>) -> bool;
        #[rust_name = "write_numbers_plainly"]
        fn writeNumbersPlainly();
    }
}

impl covers::Reply for Reply {
    fn is_wanted(&self) -> bool {
        self.is_wanted()
    }

    fn finish(self: Box<Self>, file: &[u8], width: u32) {
        self.finish_file(file, width);
    }
}

/// The window over the whole screen, and what it shows, which outlives it: the
/// fields are dropped in order.
pub struct Window {
    _window: UniquePtr<ffi::Window>,
    music: UniquePtr<Music>,
}

impl Window {
    /// Shows the music of this stage, as [`Stage::start`] takes it.
    pub fn open(
        stage: Stage,
        place: Place,
        kept_in: PathBuf,
        downloaded_in: PathBuf,
        language: &str,
    ) -> anyhow::Result<Self> {
        const NO_VIEW: &str = "the view cannot be loaded";
        ffi::write_numbers_plainly();
        let mut music = music::new(stage);
        let covers =
            music
                .as_mut()
                .context(NO_VIEW)?
                .start(place, kept_in, downloaded_in, language)?;
        #[cfg(target_os = "android")]
        super::session::open(music.as_mut().context(NO_VIEW)?, Arc::clone(&covers));
        // SAFETY: `Self` drops the music after the window; on an error, the
        // window, declared last, is dropped first.
        let mut window = unsafe { ffi::new_window(music.as_mut().context(NO_VIEW)?) };
        pictures::provide(
            window.as_mut().context(NO_VIEW)?.view_engine(),
            "music",
            COVERS_IN_MEMORY,
            move |address, reply| covers.show(address, Box::new(reply)),
        );
        if !window.as_mut().is_some_and(|window| window.open()) {
            anyhow::bail!(NO_VIEW);
        }
        Ok(Self {
            _window: window,
            music,
        })
    }

    /// Takes what is heard from the controllers, from any thread; false once
    /// the window has closed.
    pub fn listener(&self) -> Option<Box<dyn Fn(Heard) -> bool + Send + Sync>> {
        let music = self.music.as_ref()?.qt_thread();
        Some(Box::new(move |heard| {
            music.queue(move |music| music.hear(heard)).is_ok()
        }))
    }

    /// Goes back for the gesture of the system, as [`listener`](Self::listener).
    #[cfg(target_os = "android")]
    pub fn returner(&self) -> Option<Box<dyn Fn() -> bool + Send + Sync>> {
        let music = self.music.as_ref()?.qt_thread();
        Some(Box::new(move || {
            music.queue(Music::go_back_or_hide).is_ok()
        }))
    }
}
