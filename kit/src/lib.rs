//! What the applications of Hearth have in common.
//!
//! Nothing here knows what an application is for: that belongs to the crate of
//! each.

pub mod address;
pub mod files;
pub mod grid;
pub mod hearth;
pub mod http;
pub mod jellyfin;
pub mod memo;
#[cfg(any(target_os = "linux", windows))]
pub mod mounts;
pub mod notes;
pub mod readers;
pub mod worker;
