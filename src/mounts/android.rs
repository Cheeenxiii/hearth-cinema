//! The drives of Android, from what it tells the activity of them.

use std::io;
use std::path::PathBuf;

use crate::bridge::android;

/// Where the drives are, as they were last listed.
pub struct Mounts(Vec<String>);

impl Mounts {
    pub fn open() -> io::Result<Self> {
        Ok(Self(android::drives()))
    }

    /// Where they are.
    pub fn drives(&self) -> Vec<PathBuf> {
        self.0.iter().map(PathBuf::from).collect()
    }

    pub fn have_changed(&self) -> io::Result<bool> {
        Ok(android::drives() != self.0)
    }

    /// Waits until a drive comes or goes.
    pub fn wait(&mut self) -> io::Result<()> {
        loop {
            // Before they are listed: what comes meanwhile is not missed.
            let change = android::last_change();
            let drives = android::drives();
            if drives != self.0 {
                self.0 = drives;
                return Ok(());
            }
            android::wait_after(change);
        }
    }
}
