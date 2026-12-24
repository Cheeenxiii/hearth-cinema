//! A clock that goes on while the computer sleeps, as a channel does.

use std::time::Duration;

#[cfg(not(windows))]
pub fn now() -> Duration {
    use rustix::time::{ClockId, clock_gettime};

    clock_gettime(ClockId::Boottime)
        .try_into()
        .unwrap_or_default()
}

/// The clock of [`Instant`](std::time::Instant) is this one on Windows.
#[cfg(windows)]
pub fn now() -> Duration {
    use std::sync::LazyLock;
    use std::time::Instant;

    static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
    STARTED.elapsed()
}
