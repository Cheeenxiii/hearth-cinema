//! The drives of Windows, which go by a letter.

use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use crate::bridge::volumes::{self, Volume};

/// The drives are listed again this often: Windows only tells the windows of a
/// program that one comes or goes.
const PERIOD: Duration = Duration::from_secs(1);

/// The drives, as they were last listed.
pub struct Mounts(Vec<Volume>);

impl Mounts {
    pub fn open() -> io::Result<Self> {
        Ok(Self(volumes::plugged()?))
    }

    /// Where they are.
    pub fn drives(&self) -> Vec<PathBuf> {
        let drives = self.0.iter();
        drives
            .map(|drive| format!("{}:\\", drive.letter).into())
            .collect()
    }

    pub fn have_changed(&self) -> io::Result<bool> {
        Ok(volumes::plugged()? != self.0)
    }

    /// Waits until a drive comes or goes.
    pub fn wait(&mut self) -> io::Result<()> {
        loop {
            let plugged = volumes::plugged()?;
            if plugged != self.0 {
                self.0 = plugged;
                return Ok(());
            }
            thread::sleep(PERIOD);
        }
    }
}
