//! What the player plays, and who remembers the place in it.

use std::path::PathBuf;
use std::sync::Arc;

use tracing::warn;

use crate::jellyfin::{Moment, Server, Session};
use crate::places::Places;
use crate::worker::Worker;

pub struct Source {
    /// A path or an address, as libmpv reads it.
    pub location: String,
    /// The file, whose thumbnails can be made here.
    pub file: Option<PathBuf>,
    /// `None` to read it in the film.
    pub title: Option<String>,
    /// Where it starts, in seconds.
    pub start: f64,
    pub memory: Box<dyn Memory + Send>,
}

/// Keeps the place of the viewer in one film, until it is dropped.
pub trait Memory {
    fn keep(&mut self, position: f64);
    /// The film is over: the next time starts from its beginning.
    fn finish(&mut self, length: f64);
}

struct Kept {
    film: PathBuf,
    places: Places,
}

impl Memory for Kept {
    fn keep(&mut self, position: f64) {
        if let Err(error) = self.places.keep(&self.film, position) {
            warn!(%error, "the place in the film is not kept");
        }
    }

    fn finish(&mut self, _length: f64) {
        if let Err(error) = self.places.forget(&self.film) {
            warn!(%error, "the film will not start from its beginning");
        }
    }
}

/// For a film whose place cannot be kept.
struct Forgetful;

impl Memory for Forgetful {
    fn keep(&mut self, _position: f64) {}
    fn finish(&mut self, _length: f64) {}
}

/// Where the viewer has left a video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Left {
    /// It never played: their place is what it was.
    Unplayed,
    /// In seconds.
    At(f64),
    AtTheEnd,
}

/// A video of the server, which is told where the viewer is.
pub struct Video {
    pub server: Server,
    pub session: Session,
    pub id: String,
    pub title: String,
    pub start: f64,
}

struct Told {
    video: Video,
    teller: Arc<Worker>,
    position: f64,
    /// The video gave a place at least once.
    has_played: bool,
    is_over: bool,
    /// Called once the viewer has left.
    left: Option<Box<dyn FnOnce(Left) + Send>>,
}

impl Told {
    fn tell(&self, moment: Moment) {
        let (server, session) = (self.video.server.clone(), self.video.session.clone());
        let (id, position) = (self.video.id.clone(), self.position);
        self.teller.run(move || {
            if let Err(error) = server.tell(&session, &id, moment, position) {
                warn!(%error, "the server does not know the place in the film");
            }
        });
    }
}

impl Memory for Told {
    fn keep(&mut self, position: f64) {
        self.position = position;
        self.has_played = true;
        // A slow server only hears of the latest.
        if self.teller.is_idle() {
            self.tell(Moment::Progress);
        }
    }

    fn finish(&mut self, length: f64) {
        self.position = length;
        self.has_played = true;
        self.is_over = true;
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        let (moment, place) = if !self.has_played {
            (Moment::Fail, Left::Unplayed)
        } else if self.is_over {
            (Moment::Stop, Left::AtTheEnd)
        } else {
            (Moment::Stop, Left::At(self.position))
        };
        self.tell(moment);
        if let Some(left) = self.left.take() {
            left(place);
        }
    }
}

impl Source {
    /// A film on the disk; without `places`, it starts from its beginning.
    pub fn file(film: PathBuf, places: Option<Places>) -> Self {
        Self {
            location: film.to_string_lossy().into_owned(),
            title: None,
            start: places
                .as_ref()
                .and_then(|places| places.of(&film))
                .unwrap_or_default(),
            memory: match places {
                Some(places) => Box::new(Kept {
                    film: film.clone(),
                    places,
                }),
                None => Box::new(Forgetful),
            },
            file: Some(film),
        }
    }

    /// Tells the server through `teller`, and calls `left` once the viewer has
    /// left the video, whatever the reason.
    pub fn video(
        video: Video,
        teller: Arc<Worker>,
        left: impl FnOnce(Left) + Send + 'static,
    ) -> Self {
        let told = Told {
            position: video.start,
            video,
            teller,
            has_played: false,
            is_over: false,
            left: Some(Box::new(left)),
        };
        told.tell(Moment::Start);
        Self {
            location: told.video.server.video(&told.video.id),
            file: None,
            title: Some(told.video.title.clone()),
            start: told.video.start,
            memory: Box::new(told),
        }
    }
}
