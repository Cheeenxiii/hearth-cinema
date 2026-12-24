//! The drives plugged into the computer: where they are, and when one comes or
//! goes.

#[cfg_attr(windows, path = "mounts/windows.rs")]
#[cfg_attr(target_os = "linux", path = "mounts/linux.rs")]
mod system;
#[cfg(windows)]
#[allow(unsafe_code)]
mod volumes;

pub use system::Mounts;
#[cfg(windows)]
pub use volumes::never_ask;
