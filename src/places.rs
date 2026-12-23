//! Where each viewer is in the videos of the drives, which no server follows.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::files;
use crate::notes::Notes;
use crate::worker::Worker;

/// A viewer who leaves before, in seconds, had only a look.
const LOOK: f64 = 60.0;
/// Only the credits are left after this part of a video, as servers have it.
const WATCHED: f64 = 0.9;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// In seconds; zero for a video to start from its beginning.
    pub position: f64,
    /// To its end, this time or before.
    pub watched: bool,
    pub date: Timestamp,
}

/// The places of all the viewers, written on the disk away from the view.
pub struct Places {
    notes: Arc<Mutex<Notes<Place>>>,
    keeper: Worker,
}

impl Places {
    pub fn new(notes: Notes<Place>) -> io::Result<Self> {
        Ok(Self {
            notes: Arc::new(Mutex::new(notes)),
            keeper: Worker::new("places")?,
        })
    }

    pub fn of(&self, video: &str) -> Option<Place> {
        lock(&self.notes).of(video)
    }

    fn put(&self, video: &str, place: Option<Place>) {
        lock(&self.notes).put(video, place);
        let notes = Arc::clone(&self.notes);
        self.keeper.run(move || {
            let (file, notes) = lock(&notes).copy();
            if let Err(error) = files::keep(&file, &notes) {
                warn!(%error, "the place in the film is not kept");
            }
        });
    }
}

fn lock(notes: &Mutex<Notes<Place>>) -> MutexGuard<'_, Notes<Place>> {
    notes.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a viewer is in one video.
pub struct PlaceOf {
    pub places: Arc<Places>,
    pub video: String,
    /// In seconds, when it is known.
    pub length: Option<f64>,
}

impl PlaceOf {
    /// The viewer is there.
    pub fn keep(&self, position: f64) {
        let is_watched = |length| position >= length * WATCHED;
        if self.length.is_some_and(is_watched) {
            self.finish();
            return;
        }
        let before = self.places.of(&self.video);
        let watched = before.as_ref().is_some_and(|before| before.watched);
        let place = if position >= LOOK {
            Some(Place {
                position,
                watched,
                date: Timestamp::now(),
            })
        } else {
            before.filter(|_| watched).map(|before| Place {
                position: 0.0,
                ..before
            })
        };
        self.places.put(&self.video, place);
    }

    pub fn finish(&self) {
        let place = Place {
            position: 0.0,
            watched: true,
            date: Timestamp::now(),
        };
        self.places.put(&self.video, Some(place));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_follows_the_viewer() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("places.json");
        let film = PlaceOf {
            places: Arc::new(Places::new(Notes::open(file.clone())?)?),
            video: "film".to_owned(),
            length: Some(1000.0),
        };
        let kept = || {
            let place = film.places.of("film");
            place.map(|it| (it.position, it.watched))
        };
        film.keep(30.0);
        assert_eq!(kept(), None);
        film.keep(400.0);
        assert_eq!(kept(), Some((400.0, false)));
        film.keep(10.0);
        assert_eq!(kept(), None, "the viewer went back to the start");
        film.keep(950.0);
        assert_eq!(kept(), Some((0.0, true)));
        film.keep(400.0);
        assert_eq!(kept(), Some((400.0, true)), "they watch it again");
        film.keep(5.0);
        assert_eq!(kept(), Some((0.0, true)));
        let last = film.places.of("film");
        drop(film);
        assert_eq!(Notes::open(file)?.of("film"), last);
        Ok(())
    }
}
