//! What the player plays, and who remembers the place in it.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;

use tracing::warn;

use crate::jellyfin::{Moment, Server, Session};
use crate::places::Places;

pub struct Source {
    /// A path or an address, as libmpv reads it.
    pub location: String,
    /// The header that opens the address, if it takes one.
    pub header: Option<String>,
    /// The file, whose thumbnails can be made here.
    pub file: Option<PathBuf>,
    /// `None` to read it in the film.
    pub title: Option<String>,
    /// Where it starts, in seconds.
    pub start: f64,
    pub memory: Box<dyn Memory + Send>,
}

/// Keeps the place of the viewer in one film.
pub trait Memory {
    fn keep(&mut self, position: f64);
    /// The viewer leaves at this place.
    fn stop(&mut self, position: f64);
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

    fn stop(&mut self, position: f64) {
        self.keep(position);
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
    fn stop(&mut self, _position: f64) {}
    fn finish(&mut self, _length: f64) {}
}

/// Tells the server, on a thread of its own, in order.
struct Told(Sender<(Moment, f64)>);

impl Told {
    /// Calls `done` once the server knows all that was told.
    fn new(
        server: Server,
        session: Session,
        video: String,
        done: impl FnOnce() + Send + 'static,
    ) -> Self {
        let (sender, moments) = mpsc::channel();
        thread::spawn(move || {
            for (moment, position) in moments {
                if let Err(error) = server.tell(&session, &video, moment, position) {
                    warn!(%error, "the server does not know the place in the film");
                }
            }
            done();
        });
        Self(sender)
    }

    fn tell(&self, moment: Moment, position: f64) {
        // The thread lasts as long as this sender.
        let _ = self.0.send((moment, position));
    }
}

impl Memory for Told {
    fn keep(&mut self, position: f64) {
        self.tell(Moment::Progress, position);
    }

    fn stop(&mut self, position: f64) {
        self.tell(Moment::Stop, position);
    }

    fn finish(&mut self, length: f64) {
        self.tell(Moment::Stop, length);
    }
}

impl Source {
    /// A film on the disk; without `places`, it starts from its beginning.
    pub fn file(film: PathBuf, places: Option<Places>) -> Self {
        Self {
            location: film.to_string_lossy().into_owned(),
            header: None,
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

    /// A video of the server, from this position. Calls `done` once the viewer
    /// has left it and the server knows where.
    pub fn video(
        server: Server,
        session: Session,
        video: String,
        title: String,
        start: f64,
        done: impl FnOnce() + Send + 'static,
    ) -> Self {
        let location = server.video(&video);
        let header = session.header();
        let told = Told::new(server, session, video, done);
        told.tell(Moment::Start, start);
        Self {
            location,
            header: Some(header),
            file: None,
            title: Some(title),
            start,
            memory: Box::new(told),
        }
    }
}
