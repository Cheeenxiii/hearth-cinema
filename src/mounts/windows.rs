//! The drives of Windows, which go by a letter.

use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use crate::bridge::volumes;

/// The letters are read again this often, which touches no disk. Windows only
/// tells its changes to the windows of a program.
const PERIOD: Duration = Duration::from_secs(1);

/// The letters of the drives, as they were last read.
pub struct Mounts(Vec<char>);

impl Mounts {
    pub fn open() -> io::Result<Self> {
        Ok(Self(volumes::plugged()?))
    }

    /// Where they are.
    pub fn drives(&self) -> Vec<PathBuf> {
        let drives = self.0.iter();
        drives.map(|letter| format!("{letter}:\\").into()).collect()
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
