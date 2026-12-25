//! The `Touch` QML singleton: whether the application is used by touch. Then
//! nothing shows the focus, nor what the buttons do.

// The code that cxx-qt generates.
#![allow(unsafe_code)]

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use cxx_qt::{CxxQtThread, Threading};

#[cxx_qt::bridge(namespace = "hearth::kit")]
pub mod ffi {
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(bool, used, READ, NOTIFY)]
        #[qproperty(bool, types_on_system, cxx_name = "typesOnSystem", READ = types_on_system, NOTIFY = used_changed)]
        type Touch = super::TouchRust;

        /// Whether a finger types with the keyboard of the system, rather than
        /// with that of Hearth.
        #[cxx_name = "typesOnSystem"]
        fn types_on_system(self: &Touch) -> bool;
    }

    impl cxx_qt::Threading for Touch {}
    impl cxx_qt::Initialize for Touch {}

    extern "Rust" {
        #[cxx_name = "setTouched"]
        fn set_touched(is_touched: bool);
    }
}

static USED: AtomicBool = AtomicBool::new(false);
/// The singleton of the view, once it has asked for it.
static VIEW: Mutex<Option<CxxQtThread<ffi::Touch>>> = Mutex::new(None);

#[derive(Default)]
pub struct TouchRust {
    used: bool,
}

impl cxx_qt::Initialize for ffi::Touch {
    fn initialize(self: Pin<&mut Self>) {
        *VIEW.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.qt_thread());
        self.follow();
    }
}

impl ffi::Touch {
    pub fn types_on_system(&self) -> bool {
        self.used && cfg!(target_os = "android")
    }

    fn follow(mut self: Pin<&mut Self>) {
        use cxx_qt::CxxQtType;

        let is_used = is_used();
        if self.used != is_used {
            self.as_mut().rust_mut().used = is_used;
            self.used_changed();
        }
    }
}

/// Whether the last thing the application heard was a finger.
pub fn is_used() -> bool {
    USED.load(Ordering::Relaxed)
}

/// A finger touched the window, or else a button was pressed. From any thread.
pub fn set_touched(is_touched: bool) {
    if USED.swap(is_touched, Ordering::Relaxed) == is_touched {
        return;
    }
    let view = VIEW.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(view) = &*view {
        // Nothing shows it once the view is closed.
        let _ = view.queue(ffi::Touch::follow);
    }
}
