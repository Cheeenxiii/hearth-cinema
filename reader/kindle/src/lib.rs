//! Hearth Reader on a Kindle: comics and novels on electronic ink, with a finger.

pub mod device;
#[cfg(all(target_os = "linux", target_arch = "arm"))]
pub mod kindle;
