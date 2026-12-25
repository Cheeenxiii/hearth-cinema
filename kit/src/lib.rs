//! What the applications of Hearth have in common.
//!
//! Nothing here knows what an application is for: that belongs to the crate of
//! each.

pub mod files;
pub mod hearth;
pub mod http;
pub mod jellyfin;
#[cfg(any(target_os = "linux", target_os = "android", windows))]
pub mod mounts;
pub mod notes;
pub mod worker;
