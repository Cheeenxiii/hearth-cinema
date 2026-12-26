//! The `Fling` QML type: the way of what a finger threw, picture after picture.

// The code that cxx-qt generates.
#![allow(unsafe_code)]

use std::pin::Pin;
use std::time::{Duration, Instant};

use cxx_qt::CxxQtType;
use hearth_kit::fling::{Beat, Bounce, Fling};

#[cxx_qt::bridge(namespace = "hearth::kit")]
pub mod ffi {
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Fling = super::FlingRust;

        /// Whether a finger that left at this speed throws anything.
        #[qinvokable]
        fn start(self: Pin<&mut Fling>, speed: f64) -> bool;
        /// It hits the end of the view: from now on, tells how far it pulls it.
        #[qinvokable]
        fn hit(self: Pin<&mut Fling>);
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
    way: Way,
    from: Instant,
    beat: Beat,
    /// What the last picture shows, since the start.
    shown: Duration,
}

#[derive(Clone, Copy)]
enum Way {
    Free(Fling),
    Back(Bounce),
}

impl Thrown {
    fn new(way: Way) -> Self {
        Self {
            way,
            from: Instant::now(),
            beat: Beat::default(),
            shown: Duration::ZERO,
        }
    }
}

impl ffi::Fling {
    pub fn start(mut self: Pin<&mut Self>, speed: f64) -> bool {
        self.as_mut().rust_mut().0 = Fling::new(speed).map(|way| Thrown::new(Way::Free(way)));
        self.0.is_some()
    }

    pub fn hit(mut self: Pin<&mut Self>) {
        if let Some(thrown) = &mut self.as_mut().rust_mut().0
            && let Way::Free(way) = thrown.way
        {
            *thrown = Thrown::new(Way::Back(Bounce::new(way.speed(thrown.shown))));
        }
    }

    pub fn next(mut self: Pin<&mut Self>) -> f64 {
        let mut thrown = self.as_mut().rust_mut();
        let Some(thrown) = &mut thrown.0 else {
            return 0.0;
        };
        thrown.shown = thrown.beat.next(thrown.from.elapsed());
        match thrown.way {
            Way::Free(way) => way.place(thrown.shown),
            Way::Back(way) => way.place(thrown.shown),
        }
    }

    pub fn is_over(&self) -> bool {
        self.0.as_ref().is_none_or(|thrown| match thrown.way {
            Way::Free(way) => way.is_over(thrown.shown),
            Way::Back(way) => way.is_over(thrown.shown),
        })
    }
}
