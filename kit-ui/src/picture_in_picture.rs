//! The `PictureInPicture` QML singleton: whether the window of the application
//! is the small one over the other applications, where only what plays fits.
//! Never on a computer.

// The code that cxx-qt generates, and the call of Android.
#![allow(unsafe_code)]

use std::pin::Pin;
use std::sync::{Mutex, PoisonError};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};

#[cxx_qt::bridge(namespace = "hearth::kit")]
pub mod ffi {
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(bool, shown, READ, NOTIFY = changed)]
        type PictureInPicture = super::PictureInPictureRust;

        #[qsignal]
        fn changed(self: Pin<&mut PictureInPicture>);
    }

    impl cxx_qt::Threading for PictureInPicture {}
    impl cxx_qt::Initialize for PictureInPicture {}
}

#[derive(Debug, Default)]
pub struct PictureInPictureRust {
    shown: bool,
}

struct Told {
    shown: bool,
    /// The singleton of the view, once it has asked for it.
    view: Option<CxxQtThread<ffi::PictureInPicture>>,
}

static TOLD: Mutex<Told> = Mutex::new(Told {
    shown: false,
    view: None,
});

impl cxx_qt::Initialize for ffi::PictureInPicture {
    fn initialize(mut self: Pin<&mut Self>) {
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        told.view = Some(self.qt_thread());
        self.as_mut().rust_mut().shown = told.shown;
    }
}

/// `PictureInPicture.changed`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_PictureInPicture_changed(
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
    is_shown: u8,
) {
    let shown = is_shown != 0;
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    told.shown = shown;
    if let Some(view) = &told.view {
        // Nothing shows it once the view is closed.
        let _ = view.queue(move |mut view| {
            view.as_mut().rust_mut().shown = shown;
            view.changed();
        });
    }
}
