//! Hearth Reader on a Kindle: what is drawn, and what a finger does.

pub mod action;
pub mod app;
pub mod device;
pub mod icons;
#[cfg(all(target_os = "linux", target_arch = "arm"))]
pub mod kindle;
pub mod paint;
pub mod picture;
pub mod pictures;
pub mod screen;
pub mod status;
pub mod words;
