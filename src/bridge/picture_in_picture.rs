//! The `PictureInPicture` QML singleton: the small window over the other
//! applications, where only the film fits. Android alone has one.

// The code that cxx-qt generates, and the calls of Android.
#![allow(unsafe_code)]

use std::pin::Pin;
use std::sync::{Mutex, PoisonError};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;

#[cxx_qt::bridge(namespace = "hearth::cinema")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the header that defines
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    // SAFETY: declared with the header that defines it; it takes values alone,
    // and any thread may call it.
    unsafe extern "C++" {
        include!("hearth-cinema/picture_in_picture.h");
        #[rust_name = "offer_to_system"]
        fn offerPictureInPicture(film: i32, has_picture: bool, shape: f64, play: &str, pause: &str);
        #[rust_name = "enter_system_window"]
        fn enterPictureInPicture();
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// The window of the application is the small one.
        #[qproperty(bool, shown, READ, NOTIFY = changed)]
        /// The system has one, which is known once a film was offered to it.
        #[qproperty(bool, possible, READ, NOTIFY = changed)]
        type PictureInPicture = super::PictureInPictureRust;

        /// Puts the film that was offered in the small window.
        #[qinvokable]
        fn enter(self: &PictureInPicture);

        #[qinvokable]
        fn offer(
            self: &PictureInPicture,
            film: i32,
            has_picture: bool,
            shape: f64,
            play: &QString,
            pause: &QString,
        );

        #[qsignal]
        fn changed(self: Pin<&mut PictureInPicture>);
    }

    impl cxx_qt::Threading for PictureInPicture {}
    impl cxx_qt::Initialize for PictureInPicture {}
}

#[derive(Debug, Default)]
pub struct PictureInPictureRust {
    shown: bool,
    possible: bool,
}

struct Told {
    shown: bool,
    possible: bool,
    /// The singleton of the view, once it has asked for it.
    view: Option<CxxQtThread<ffi::PictureInPicture>>,
}

static TOLD: Mutex<Told> = Mutex::new(Told {
    shown: false,
    possible: false,
    view: None,
});

impl ffi::PictureInPicture {
    fn enter(&self) {
        ffi::enter_system_window();
    }

    fn offer(&self, film: i32, has_picture: bool, shape: f64, play: &QString, pause: &QString) {
        let (play, pause) = (play.to_string(), pause.to_string());
        ffi::offer_to_system(film, has_picture, shape, &play, &pause);
    }
}

impl cxx_qt::Initialize for ffi::PictureInPicture {
    fn initialize(mut self: Pin<&mut Self>) {
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        told.view = Some(self.qt_thread());
        *self.as_mut().rust_mut() = PictureInPictureRust {
            shown: told.shown,
            possible: told.possible,
        };
    }
}

/// Keeps what Java tells, and tells the view.
#[cfg(target_os = "android")]
fn keep(change: impl Fn(&mut bool, &mut bool) + Send + Copy + 'static) {
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    let Told {
        shown,
        possible,
        view,
    } = &mut *told;
    change(shown, possible);
    if let Some(view) = view {
        // Nothing shows it once the view is closed.
        let _ = view.queue(move |mut view| {
            let mut state = view.as_mut().rust_mut();
            let state = &mut *state;
            change(&mut state.shown, &mut state.possible);
            view.changed();
        });
    }
}

/// `PictureInPicture.tellShown`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_hearth_1cinema_PictureInPicture_tellShown(
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
    is_shown: u8,
) {
    keep(move |shown, _| *shown = is_shown != 0);
}

/// `PictureInPicture.tellPossible`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_hearth_1cinema_PictureInPicture_tellPossible(
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
    is_possible: u8,
) {
    keep(move |_, possible| *possible = is_possible != 0);
}
