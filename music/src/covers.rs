//! The covers that the view shows, read on a thread of their own.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hearth_kit::worker::Worker;
use tracing::warn;

use crate::track::Track;

/// As wide as a cover is ever shown. A server gives none wider.
const WIDEST: u32 = 1440;

/// A view that waits for a cover. Dropped, it shows none.
pub trait Reply: Send {
    fn is_wanted(&self) -> bool;

    /// Gives the file of a picture, to show at most `width` wide.
    fn finish(self: Box<Self>, file: &[u8], width: u32);
}

/// The song that plays, and the file of its cover once it is read: the view
/// asks for it in several sizes.
#[derive(Default)]
struct Current {
    /// Tells apart the songs in the addresses of their covers.
    number: u32,
    track: Option<Track>,
    file: Option<Option<Arc<[u8]>>>,
}

pub struct Covers {
    current: Arc<Mutex<Current>>,
    worker: Worker,
}

fn lock(current: &Mutex<Current>) -> MutexGuard<'_, Current> {
    current.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Covers {
    pub fn open() -> io::Result<Self> {
        Ok(Self {
            current: Arc::default(),
            worker: Worker::new("covers")?,
        })
    }

    /// Shows the cover of this song from now on, and gives its number.
    pub fn follow(&self, track: Option<Track>) -> u32 {
        let mut current = lock(&self.current);
        let number = current.number.wrapping_add(1);
        *current = Current {
            number,
            track,
            file: None,
        };
        number
    }

    /// Answers a view that asks for `<number>/<width>`.
    pub fn show(&self, address: &str, reply: Box<dyn Reply>) {
        let Some((number, width)) = address
            .split_once('/')
            .and_then(|(number, width)| Some((number.parse().ok()?, width.parse().ok()?)))
        else {
            return;
        };
        let current = Arc::clone(&self.current);
        self.worker.run(move || {
            if reply.is_wanted()
                && let Some(file) = read(&current, number)
            {
                reply.finish(&file, width);
            }
        });
    }
}

/// `None` as well when another song plays by now.
fn read(current: &Mutex<Current>, number: u32) -> Option<Arc<[u8]>> {
    let is_same = |it: &MutexGuard<'_, Current>| it.number == number;
    let track = {
        let current = Some(lock(current)).filter(is_same)?;
        if let Some(file) = &current.file {
            return file.clone();
        }
        current.track.clone()?
    };
    let file = track.cover(WIDEST).unwrap_or_else(|error| {
        warn!(%error, "a cover is not read");
        None
    });
    let file: Option<Arc<[u8]>> = file.map(Arc::from);
    if let Some(mut current) = Some(lock(current)).filter(is_same) {
        current.file = Some(file.clone());
    }
    file
}
