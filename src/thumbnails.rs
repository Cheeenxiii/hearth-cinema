//! The thumbnails of the seek bar: one picture of the film every
//! [`STEP`] seconds, made by reading the film a second time, away from the
//! playback.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;

use tracing::{debug, warn};

use crate::frames::{Error, Frames, jpeg};
use crate::playback::STEP;

const WIDTH: u32 = 320;

#[derive(Debug, Clone)]
enum Thumbnail {
    Missing,
    Made(Arc<[u8]>),
    /// The film has no picture there that can be read.
    Unreadable,
}

/// The thumbnails of one film, as JPEG files. They are made as long as this
/// is held.
#[derive(Debug, Default)]
pub struct Thumbnails(Mutex<Shelf>);

#[derive(Debug, Default)]
struct Shelf {
    thumbnails: Vec<Thumbnail>,
    /// The thumbnail the viewer is at: the nearest are made first.
    wanted: usize,
    /// Whether a thread is making them.
    making: bool,
}

impl Shelf {
    /// The next thumbnail to make; without one, the thread ends.
    fn next(&mut self) -> Option<usize> {
        let next = self
            .thumbnails
            .iter()
            .enumerate()
            .filter(|(_, thumbnail)| matches!(thumbnail, Thumbnail::Missing))
            .map(|(index, _)| index)
            .min_by_key(|index| index.abs_diff(self.wanted));
        self.making = next.is_some();
        next
    }
}

impl Thumbnails {
    /// Starts to make the thumbnails of the film at `path`, of `length`
    /// seconds, and calls `made` with the index of each. Called again once the
    /// film proves longer, makes those that are missing.
    pub fn make(
        self: &Arc<Self>,
        path: PathBuf,
        length: f64,
        made: impl Fn(usize) + Send + 'static,
    ) -> io::Result<()> {
        let mut shelf = self.shelf();
        let count = count(length).max(shelf.thumbnails.len());
        shelf.thumbnails.resize(count, Thumbnail::Missing);
        if shelf.making || shelf.next().is_none() {
            return Ok(());
        }
        drop(shelf);
        let shelf = Arc::downgrade(self);
        thread::Builder::new()
            .name("thumbnails".into())
            .spawn(move || {
                if let Err(error) = make_all(&path, &shelf, made) {
                    warn!(%error, "the seek bar has no thumbnails");
                }
            })?;
        Ok(())
    }

    /// How many there are; none before [`Self::make`].
    pub fn count(&self) -> usize {
        self.shelf().thumbnails.len()
    }

    /// The JPEG file of a thumbnail, once it is made.
    pub fn get(&self, index: usize) -> Option<Arc<[u8]>> {
        match self.shelf().thumbnails.get(index) {
            Some(Thumbnail::Made(jpeg)) => Some(Arc::clone(jpeg)),
            _ => None,
        }
    }

    /// Tells where the viewer is, in seconds.
    pub fn want(&self, position: f64) {
        self.shelf().wanted = index_at(position);
    }

    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How many thumbnails a film of `length` seconds has.
pub fn count(length: f64) -> usize {
    index_at(length) + 1
}

/// The thumbnail shown for a position in the film.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn index_at(position: f64) -> usize {
    (position / STEP).max(0.0) as usize
}

fn make_all(path: &Path, shelf: &Weak<Thumbnails>, made: impl Fn(usize)) -> Result<(), Error> {
    let mut frames = Frames::open(path)?;
    while let Some(thumbnails) = shelf.upgrade() {
        let Some(index) = thumbnails.shelf().next() else {
            debug!("every thumbnail is made");
            break;
        };
        // Not held while decoding, so that closing the film ends this.
        drop(thumbnails);
        let picture = frames
            .picture(index as f64 * STEP, WIDTH)
            .and_then(|picture| jpeg(&picture));
        let Some(thumbnails) = shelf.upgrade() else {
            break;
        };
        if let Some(slot) = thumbnails.shelf().thumbnails.get_mut(index) {
            *slot = match &picture {
                Ok(jpeg) => Thumbnail::Made(jpeg.as_slice().into()),
                Err(_) => Thumbnail::Unreadable,
            };
        }
        drop(thumbnails);
        match picture {
            Ok(_) => made(index),
            Err(error) => debug!(index, %error, "no thumbnail"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_missing_thumbnail_is_made_first() {
        let mut shelf = Shelf {
            thumbnails: vec![Thumbnail::Missing; 6],
            wanted: 3,
            making: false,
        };
        let mut order = Vec::new();
        while let Some(index) = shelf.next() {
            order.push(index);
            shelf.thumbnails[index] = Thumbnail::Unreadable;
        }
        assert_eq!(order, [3, 2, 4, 1, 5, 0]);
    }

    #[test]
    fn a_position_shows_the_thumbnail_before_it() {
        assert_eq!(index_at(-1.0), 0);
        assert_eq!(index_at(9.9), 0);
        assert_eq!(index_at(10.0), 1);
        assert_eq!(index_at(888.0), 88);
    }
}
