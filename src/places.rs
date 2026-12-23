//! Where each viewer is in the videos of the drives, which no server follows.

use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::notes::Notes;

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

pub type Places = Arc<Mutex<Notes<Place>>>;

/// Where a viewer is in one video.
pub struct PlaceOf {
    pub places: Places,
    pub video: String,
    /// In seconds, when it is known.
    pub length: Option<f64>,
}

impl PlaceOf {
    /// The viewer is there.
    pub fn keep(&self, position: f64) {
        if self
            .length
            .is_some_and(|length| position >= length * WATCHED)
        {
            self.finish();
        } else {
            self.change(|before| {
                if position >= LOOK {
                    Some(Place {
                        position,
                        watched: before.is_some_and(|before| before.watched),
                        date: Timestamp::now(),
                    })
                } else {
                    before.filter(|before| before.watched).map(|before| Place {
                        position: 0.0,
                        ..before
                    })
                }
            });
        }
    }

    pub fn finish(&self) {
        self.change(|_| {
            Some(Place {
                position: 0.0,
                watched: true,
                date: Timestamp::now(),
            })
        });
    }

    /// Keeps another place, or none.
    fn change(&self, change: impl FnOnce(Option<Place>) -> Option<Place>) {
        let mut places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        let before = places.of(&self.video);
        let kept = match change(before.clone()) {
            Some(place) => places.keep(&self.video, place),
            None if before.is_some() => places.forget(&self.video),
            None => Ok(()),
        };
        if let Err(error) = kept {
            warn!(%error, "the place in the film is not kept");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_follows_the_viewer() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let places = Notes::open(directory.path().join("places.json"))?;
        let film = PlaceOf {
            places: Arc::new(Mutex::new(places)),
            video: "film".to_owned(),
            length: Some(1000.0),
        };
        let kept = || {
            let places = film.places.lock().unwrap_or_else(PoisonError::into_inner);
            places.of("film").map(|it| (it.position, it.watched))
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
        Ok(())
    }
}
