//! The pictures that a view asks for, read on other threads.

#![allow(unsafe_code)]

use std::pin::Pin;

use cxx::UniquePtr;
use cxx_qt_lib::{QQmlEngine, QString};

#[cxx::bridge(namespace = "hearth::kit")]
mod ffi {
    // SAFETY: declared with the header that defines them; the engine owns what
    // `providePictures` gives it.
    unsafe extern "C++" {
        include!("hearth-kit-ui/pictures.h");
        #[namespace = ""]
        type QQmlEngine = cxx_qt_lib::QQmlEngine;
        #[namespace = ""]
        type QString = cxx_qt_lib::QString;

        #[rust_name = "provide_pictures"]
        fn providePictures(
            engine: Pin<&mut QQmlEngine>,
            name: &QString,
            memory: usize,
            pictures: Box<Pictures>,
        );

        type Reply;
        fn wanted(self: &Reply) -> bool;
        #[rust_name = "finish_file"]
        fn finishFile(self: Pin<&mut Reply>, file: &[u8], width: u32);
        #[rust_name = "finish_pixels"]
        fn finishPixels(self: Pin<&mut Reply>, width: u32, height: u32, pixels: &[u8]);
    }

    extern "Rust" {
        type Pictures;
        /// Called from any thread.
        fn read(self: &Pictures, address: &str, reply: UniquePtr<Reply>);
    }
}

// SAFETY: it only holds a QPromise, which any one thread may fulfil, and a size.
unsafe impl Send for ffi::Reply {}

/// A view that waits for a picture. Once dropped, the picture is missing.
pub struct Reply(UniquePtr<ffi::Reply>);

impl Reply {
    /// Whether the view still waits for it.
    pub fn is_wanted(&self) -> bool {
        self.0.as_ref().is_some_and(ffi::Reply::wanted)
    }

    /// Gives a JPEG, PNG or GIF file, to show at most `width` wide.
    pub fn finish_file(mut self, file: &[u8], width: u32) {
        if let Some(reply) = self.0.as_mut() {
            reply.finish_file(file, width);
        }
    }

    /// Gives the pixels: red, green, blue and opacity, which the colours are
    /// already multiplied by. In another number than the size asks for, the
    /// picture is missing.
    pub fn finish_pixels(mut self, width: u32, height: u32, pixels: &[u8]) {
        if let Some(reply) = self.0.as_mut() {
            reply.finish_pixels(width, height, pixels);
        }
    }
}

type Read = dyn Fn(&str, Reply) + Send + Sync;

struct Pictures(Box<Read>);

impl Pictures {
    fn read(&self, address: &str, reply: UniquePtr<ffi::Reply>) {
        (self.0)(address, Reply(reply));
    }
}

/// Has `read` find what the views ask for at `image://<name>/<address>`. Qt
/// calls it from any thread, and it must not wait for the picture. Up to `memory`
/// bytes of the pictures that come from files are there at once the next time.
pub fn provide(
    engine: Pin<&mut QQmlEngine>,
    name: &str,
    memory: usize,
    read: impl Fn(&str, Reply) + Send + Sync + 'static,
) {
    let pictures = Box::new(Pictures(Box::new(read)));
    ffi::provide_pictures(engine, &QString::from(name), memory, pictures);
}
