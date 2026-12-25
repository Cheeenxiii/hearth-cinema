//! The `SafeArea` QML singleton: what the system has over each side of the
//! window, its bars or the cutout of the screen. Nothing on a computer.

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
        #[qproperty(f32, left, READ, NOTIFY = changed)]
        #[qproperty(f32, top, READ, NOTIFY = changed)]
        #[qproperty(f32, right, READ, NOTIFY = changed)]
        #[qproperty(f32, bottom, READ, NOTIFY = changed)]
        type SafeArea = super::SafeAreaRust;

        #[qsignal]
        fn changed(self: Pin<&mut SafeArea>);
    }

    impl cxx_qt::Threading for SafeArea {}
    impl cxx_qt::Initialize for SafeArea {}
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SafeAreaRust {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

struct Told {
    area: SafeAreaRust,
    /// The singleton of the view, once it has asked for it.
    view: Option<CxxQtThread<ffi::SafeArea>>,
}

static TOLD: Mutex<Told> = Mutex::new(Told {
    area: SafeAreaRust {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    },
    view: None,
});

impl cxx_qt::Initialize for ffi::SafeArea {
    fn initialize(mut self: Pin<&mut Self>) {
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        told.view = Some(self.qt_thread());
        *self.as_mut().rust_mut() = told.area;
    }
}

/// `Stage.changed`, in points.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_kit_Stage_changed(
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) {
    let area = SafeAreaRust {
        left,
        top,
        right,
        bottom,
    };
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    told.area = area;
    if let Some(view) = &told.view {
        // Nothing shows it once the view is closed.
        let _ = view.queue(move |mut view| {
            *view.as_mut().rust_mut() = area;
            view.changed();
        });
    }
}
