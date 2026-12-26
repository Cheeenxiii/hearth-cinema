//! The thumbnails of the seek bar: one picture of the film every
//! [`STEP`] seconds, away from the playback.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;

use tracing::{debug, info};

use crate::frames::{self, Frames, jpeg};
use crate::playback::STEP;

/// How wide they are, in pixels, when the film is as wide.
pub const WIDTH: u32 = 320;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Film(#[from] frames::Error),
    #[error("no picture there")]
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Thumbnail {
    pub jpeg: Arc<[u8]>,
    /// `None` when it is the whole picture.
    pub area: Option<Area>,
    /// Its width over its height.
    pub proportions: f64,
}

/// In a picture, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Where the thumbnails of a film are taken.
pub trait Taken {
    /// The one of `position`, in seconds.
    fn at(&mut self, position: f64) -> Result<Thumbnail, Error>;
}

/// Opens them, on the thread that makes the thumbnails.
pub type Open = Arc<dyn Fn() -> Result<Box<dyn Taken>, Error> + Send + Sync>;

/// What happens to the thumbnails of a film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// There will be some.
    Opened,
    Made(usize),
}

/// Reads the film a second time.
pub fn of_file(path: PathBuf) -> Open {
    Arc::new(move || Ok(Box::new(Frames::open(&path)?)))
}

impl Taken for Frames {
    fn at(&mut self, position: f64) -> Result<Thumbnail, Error> {
        let picture = self.picture(position, WIDTH)?;
        Ok(Thumbnail {
            jpeg: jpeg(&picture)?.into(),
            area: None,
            proportions: f64::from(picture.width()) / f64::from(picture.height()),
        })
    }
}

#[derive(Debug, Clone)]
enum Slot {
    Missing,
    Made(Thumbnail),
    /// None can be had there.
    Lost,
}

/// The thumbnails of one film. They are made as long as this is held.
#[derive(Debug, Default)]
pub struct Thumbnails(Mutex<Shelf>);

#[derive(Debug, Default)]
struct Shelf {
    slots: Vec<Slot>,
    /// Whether some can be made, as far as is known.
    is_open: bool,
    /// The thumbnail the viewer is at: the nearest are made first.
    wanted: usize,
    /// Whether a thread is making them.
    making: bool,
}

impl Shelf {
    /// The next thumbnail to make; without one, the thread ends.
    fn next(&mut self) -> Option<usize> {
        let next = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| matches!(slot, Slot::Missing))
            .map(|(index, _)| index)
            .min_by_key(|index| index.abs_diff(self.wanted));
        self.making = next.is_some();
        next
    }
}

impl Thumbnails {
    /// Starts to make the thumbnails of a film of `length` seconds, and calls
    /// `report` as they come. Called again once the film proves longer, makes
    /// those that are missing.
    pub fn make(
        self: &Arc<Self>,
        open: Open,
        length: f64,
        report: impl Fn(Event) + Send + 'static,
    ) -> io::Result<()> {
        let mut shelf = self.shelf();
        let count = count(length).max(shelf.slots.len());
        shelf.slots.resize(count, Slot::Missing);
        if shelf.making || shelf.next().is_none() {
            return Ok(());
        }
        drop(shelf);
        let shelf = Arc::downgrade(self);
        thread::Builder::new()
            .name("thumbnails".into())
            .spawn(move || {
                let pictures = open();
                let Some(thumbnails) = shelf.upgrade() else {
                    return;
                };
                let pictures = match pictures {
                    Ok(pictures) => pictures,
                    Err(error) => {
                        info!(%error, "the seek bar has no thumbnails");
                        thumbnails.shelf().making = false;
                        return;
                    }
                };
                thumbnails.shelf().is_open = true;
                drop(thumbnails);
                report(Event::Opened);
                make_all(pictures, &shelf, report);
            })?;
        Ok(())
    }

    /// Those of the pictures of the film, once one is made.
    pub fn proportions(&self) -> Option<f64> {
        self.shelf().slots.iter().find_map(|slot| match slot {
            Slot::Made(thumbnail) => Some(thumbnail.proportions),
            _ => None,
        })
    }

    /// How many there are, or will be.
    pub fn count(&self) -> usize {
        let shelf = self.shelf();
        if shelf.is_open { shelf.slots.len() } else { 0 }
    }

    /// A thumbnail, once it is made.
    pub fn get(&self, index: usize) -> Option<Thumbnail> {
        match self.shelf().slots.get(index) {
            Some(Slot::Made(thumbnail)) => Some(thumbnail.clone()),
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

fn make_all(mut pictures: Box<dyn Taken>, shelf: &Weak<Thumbnails>, report: impl Fn(Event)) {
    while let Some(thumbnails) = shelf.upgrade() {
        let Some(index) = thumbnails.shelf().next() else {
            debug!("every thumbnail is made");
            break;
        };
        // Not held meanwhile, so that closing the film ends this.
        drop(thumbnails);
        let thumbnail = pictures.at(index as f64 * STEP);
        let Some(thumbnails) = shelf.upgrade() else {
            break;
        };
        let (slot, error) = match thumbnail {
            Ok(thumbnail) => (Slot::Made(thumbnail), None),
            Err(error) => (Slot::Lost, Some(error)),
        };
        if let Some(place) = thumbnails.shelf().slots.get_mut(index) {
            *place = slot;
        }
        drop(thumbnails);
        match error {
            None => report(Event::Made(index)),
            Some(error) => debug!(index, %error, "no thumbnail"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_missing_thumbnail_is_made_first() {
        let mut shelf = Shelf {
            slots: vec![Slot::Missing; 6],
            is_open: true,
            wanted: 3,
            making: false,
        };
        let mut order = Vec::new();
        while let Some(index) = shelf.next() {
            order.push(index);
            shelf.slots[index] = Slot::Lost;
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
