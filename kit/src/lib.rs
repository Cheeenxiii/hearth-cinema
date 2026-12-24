//! What the applications of Hearth have in common.
//!
//! Nothing here knows what an application is for: films, comics and music each
//! have a crate of their own.

pub mod files;
pub mod hearth;
#[cfg(any(target_os = "linux", windows))]
pub mod mounts;
pub mod notes;
pub mod worker;
