//! The window that shows a film (`cpp/player_window.h`).

use std::sync::Arc;

use cxx::{ExternType, UniquePtr, type_id};
use cxx_qt::{CxxQtThread, Threading};

use crate::bridge::player::{self, ffi::Player};
use crate::language::translation;
use crate::player::PlayerRust;
use crate::thumbnails::Thumbnails as Shelf;

#[cxx::bridge(namespace = "hearth::cinema")]
mod ffi {
    // SAFETY: declared with the header that defines them; `prepareQt` only
    // sets the graphics API and the numeric locale, and `installTranslation`
    // gives the application a translator.
    unsafe extern "C++" {
        include!("hearth-cinema/player_window.h");
        type Player = crate::bridge::player::ffi::Player;
        #[namespace = ""]
        type mpv_handle = super::MpvHandle;
        type PlayerWindow;

        fn open(self: Pin<&mut PlayerWindow>) -> bool;
        /// The player and the film must outlive the window.
        #[rust_name = "new_player_window"]
        unsafe fn newPlayerWindow(
            player: Pin<&mut Player>,
            film: *mut mpv_handle,
            thumbnails: Box<Thumbnails>,
        ) -> UniquePtr<PlayerWindow>;
        #[rust_name = "prepare_qt"]
        fn prepareQt();
        #[rust_name = "install_translation"]
        fn installTranslation();
    }

    extern "Rust" {
        type Thumbnails;

        /// The JPEG file of a thumbnail; empty when it is not made. Called
        /// from any thread.
        fn jpeg(self: &Thumbnails, index: u32) -> Vec<u8>;

        fn translation(language: &str) -> &'static [u8];
    }
}

pub use ffi::{install_translation, prepare_qt};

/// [`libmpv2_sys::mpv_handle`], as cxx knows it.
#[repr(transparent)]
struct MpvHandle(libmpv2_sys::mpv_handle);

// SAFETY: the same type as the `mpv_handle` of <mpv/client.h>, which is only
// used behind a pointer.
unsafe impl ExternType for MpvHandle {
    type Id = type_id!("mpv_handle");
    type Kind = cxx::kind::Opaque;
}

struct Thumbnails(Arc<Shelf>);

impl Thumbnails {
    fn jpeg(&self, index: u32) -> Vec<u8> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.0.get(index))
            .map(|jpeg| jpeg.to_vec())
            .unwrap_or_default()
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the player's view cannot be loaded")]
pub struct ViewError;

/// The window of a film and its player, dropped window first.
pub struct Window {
    _window: UniquePtr<ffi::PlayerWindow>,
    player: UniquePtr<Player>,
}

impl Window {
    /// Shows the film of this player over the whole screen.
    pub fn open(state: PlayerRust) -> Result<Self, ViewError> {
        let film = state.film().client().cast::<MpvHandle>();
        let thumbnails = Box::new(Thumbnails(Arc::clone(state.thumbnails())));
        let mut player = player::new(state);
        let pinned = player.as_mut().ok_or(ViewError)?;
        // SAFETY: the player owns the film, and `Window` drops it after the
        // window, its fields being dropped in order.
        let mut window = unsafe { ffi::new_player_window(pinned, film, thumbnails) };
        if window.as_mut().is_some_and(|window| window.open()) {
            Ok(Self {
                _window: window,
                player,
            })
        } else {
            Err(ViewError)
        }
    }

    /// For what happens on other threads.
    pub fn qt_thread(&self) -> Option<CxxQtThread<Player>> {
        self.player.as_ref().map(Threading::qt_thread)
    }
}
