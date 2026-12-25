//! The drives plugged into the computer: where they are, and when one comes or
//! goes.

#[cfg_attr(windows, path = "mounts/windows.rs")]
#[cfg_attr(target_os = "linux", path = "mounts/linux.rs")]
#[cfg_attr(target_os = "android", path = "mounts/android.rs")]
mod system;
#[cfg(windows)]
#[allow(unsafe_code)]
mod volumes;

pub use system::Mounts;
#[cfg(target_os = "android")]
pub use system::tell;
#[cfg(windows)]
pub use volumes::never_ask;

/// Where the system only lets an application read the drives once its owner
/// agrees. The application then starts again.
#[derive(Debug, Clone, Copy)]
pub struct Access {
    pub is_given: bool,
    /// Has the system ask them, or show them what they answered; `None` when it
    /// has no way to.
    pub ask: Option<fn()>,
}
