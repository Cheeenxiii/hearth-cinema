//! Where the application keeps its files, and the room that is left for them.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hearth_kit::covers::{self, Covers};
use hearth_kit::files;
use tracing::warn;

const APPLICATION: &str = "hearth-reader";
/// In bytes: what is left free on the device, for all that the system writes.
const RESERVE: u64 = 1 << 29;

/// Where what must last is kept. `None` without a home.
pub fn state() -> Option<PathBuf> {
    files::state(APPLICATION)
}

/// Where the books are kept that are read without their server.
pub fn data() -> Option<PathBuf> {
    files::data(APPLICATION)
}

/// What can be fetched again.
pub fn cache() -> Option<PathBuf> {
    files::cache(APPLICATION)
}

/// Keeps the covers of the servers in this directory, which can be fetched again;
/// without them when it cannot be used.
pub fn covers(directory: PathBuf) -> Option<Arc<Covers>> {
    let covers = Covers::open(directory, covers::MOST);
    covers
        .inspect_err(|error| warn!(%error, "no cover can be kept on this device"))
        .ok()
}

/// How much is free there, in bytes.
pub fn room(directory: &Path) -> io::Result<u64> {
    let there = rustix::fs::statvfs(directory)?;
    Ok(there.f_bavail.saturating_mul(there.f_frsize))
}

/// Fails when a file of this length would leave too little room there.
pub fn make_sure_of_room(directory: &Path, length: u64) -> io::Result<()> {
    if room(directory)? < length.saturating_add(RESERVE) {
        return Err(io::ErrorKind::StorageFull.into());
    }
    Ok(())
}
