//! The drives of Android: only the activity knows them, and tells them.

use std::io;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

static TOLD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static CHANGED: Condvar = Condvar::new();

/// Tells where the drives are, each time that one comes or goes. They are listed
/// one thread at a time: the last list is the last one told.
pub fn tell(list: impl FnOnce() -> Vec<PathBuf>) {
    let mut told = told();
    *told = list();
    drop(told);
    CHANGED.notify_all();
}

fn told() -> MutexGuard<'static, Vec<PathBuf>> {
    TOLD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the drives are, as they were last read.
pub struct Mounts(Vec<PathBuf>);

impl Mounts {
    pub fn open() -> io::Result<Self> {
        Ok(Self(told().clone()))
    }

    /// Where they are.
    pub fn drives(&self) -> Vec<PathBuf> {
        self.0.clone()
    }

    pub fn have_changed(&self) -> io::Result<bool> {
        Ok(*told() != self.0)
    }

    /// Waits until a drive comes or goes.
    pub fn wait(&mut self) -> io::Result<()> {
        let told = CHANGED.wait_while(told(), |drives| *drives == self.0);
        self.0 = told.unwrap_or_else(PoisonError::into_inner).clone();
        Ok(())
    }
}
