//! The `Fling` QML type: the way of what a finger threw, picture after picture.

// The code that cxx-qt generates.
#![allow(unsafe_code)]

use std::pin::Pin;
use std::time::{Duration, Instant};

use cxx_qt::CxxQtType;
use hearth_kit::fling::{Beat, Fling};

#[cxx_qt::bridge(namespace = "hearth::kit")]
pub mod ffi {
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Fling = super::FlingRust;

        /// Whether a finger that left at this speed throws anything.
        #[qinvokable]
        fn start(self: Pin<&mut Fling>, speed: f64) -> bool;
        /// Where it is on the next picture, from where it started.
        #[qinvokable]
        fn next(self: Pin<&mut Fling>) -> f64;
        #[qinvokable]
        #[cxx_name = "isOver"]
        fn is_over(self: &Fling) -> bool;
    }
}

#[derive(Default)]
pub struct FlingRust(Option<Thrown>);

struct Thrown {
    way: Fling,
    from: Instant,
    beat: Beat,
    /// What the last picture shows, since the start.
    shown: Duration,
}

impl ffi::Fling {
    pub fn start(mut self: Pin<&mut Self>, speed: f64) -> bool {
        self.as_mut().rust_mut().0 = Fling::new(speed).map(|way| Thrown {
            way,
            from: Instant::now(),
            beat: Beat::default(),
            shown: Duration::ZERO,
        });
        self.0.is_some()
    }

    pub fn next(mut self: Pin<&mut Self>) -> f64 {
        let mut thrown = self.as_mut().rust_mut();
        let Some(thrown) = &mut thrown.0 else {
            return 0.0;
        };
        thrown.shown = thrown.beat.next(thrown.from.elapsed());
        thrown.way.place(thrown.shown)
    }

    pub fn is_over(&self) -> bool {
        self.0
            .as_ref()
            .is_none_or(|thrown| thrown.way.is_over(thrown.shown))
    }
}
