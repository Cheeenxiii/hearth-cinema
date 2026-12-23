//! What the player plays, and who remembers the place in it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tracing::warn;

use crate::jellyfin::{Moment, Server, Session};
use crate::notes::Notes;
use crate::playback::Course;
use crate::preferences::Size;
use crate::tracks::{Choice, SubtitlesFile, Wishes};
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
    pub wishes: Wishes,
    pub subtitles_size: Size,
    /// Finds the subtitles that are in files of their own, which may take a
    /// while.
    pub find_subtitles: Option<FindSubtitles>,
    /// Finds the course of the film while it plays.
    pub find_course: Option<FindCourse>,
    pub memory: Box<dyn Memory + Send>,
}

pub type FindSubtitles = Box<dyn FnOnce() -> Vec<SubtitlesFile> + Send>;
pub type FindCourse = Box<dyn FnOnce() -> (Course, Option<NextVideo>) + Send>;

/// The video that follows another.
pub struct NextVideo {
    pub title: String,
    /// The address of its picture, for the view.
    pub still: Option<String>,
    /// Plays it, once the video before is left; told whether the viewer was
    /// there during that one.
    pub play: Box<dyn FnOnce(bool) + Send>,
}

/// Keeps the place of the viewer in one film, until it is dropped.
pub trait Memory {
    fn keep(&mut self, position: f64);
    /// The viewer chose voices or subtitles.
    fn choose(&mut self, choice: &Choice);
    /// The film is over: the next time starts from its beginning.
    fn finish(&mut self, length: f64);
}

/// What is remembered of the films on the disk; nothing without a directory
/// to keep it.
#[derive(Default)]
pub struct Notebook {
    pub places: Option<Notes<f64>>,
    pub choices: Option<Notes<Choice>>,
}

struct Kept {
    film: String,
    notebook: Notebook,
}

impl Memory for Kept {
    fn keep(&mut self, position: f64) {
        if let Some(places) = &mut self.notebook.places
            && let Err(error) = places.keep(&self.film, position)
        {
            warn!(%error, "the place in the film is not kept");
        }
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &mut self.notebook.choices {
            keep_choice(choices, &self.film, choice);
        }
    }

    fn finish(&mut self, _length: f64) {
        if let Some(places) = &mut self.notebook.places
            && let Err(error) = places.forget(&self.film)
        {
            warn!(%error, "the film will not start from its beginning");
        }
    }
}

fn keep_choice(choices: &mut Notes<Choice>, title: &str, choice: &Choice) {
    if let Err(error) = choices.keep(title, choice.clone()) {
        warn!(%error, "the voices and the subtitles are not kept");
    }
}

/// What the viewer chose for the titles of the server.
pub type Choices = Arc<Mutex<Notes<Choice>>>;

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
    pub wishes: Wishes,
    pub subtitles_size: Size,
}

struct Told {
    video: Video,
    /// Where the choices are kept, and the name of this one there.
    choices: Option<(Choices, String)>,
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

    fn choose(&mut self, choice: &Choice) {
        if let Some((choices, title)) = &self.choices {
            let mut choices = choices.lock().unwrap_or_else(PoisonError::into_inner);
            keep_choice(&mut choices, title, choice);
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
    /// A film on the disk.
    pub fn file(film: PathBuf, notebook: Notebook, wishes: Wishes) -> Self {
        let name = film.to_string_lossy().into_owned();
        let place = notebook.places.as_ref().and_then(|it| it.of(&name));
        let choice = notebook.choices.as_ref().and_then(|it| it.of(&name));
        Self {
            location: name.clone(),
            file: Some(film),
            title: None,
            start: place.unwrap_or_default(),
            wishes: Wishes {
                choice: choice.unwrap_or_default(),
                ..wishes
            },
            subtitles_size: Size::default(),
            find_subtitles: None,
            find_course: None,
            memory: Box::new(Kept {
                film: name,
                notebook,
            }),
        }
    }

    /// Tells the server through `teller`, keeps the choice of the viewer in
    /// `choices` under a name, and calls `left` once they have left the video,
    /// whatever the reason.
    pub fn video(
        video: Video,
        teller: Arc<Worker>,
        choices: Option<(Choices, String)>,
        find_course: FindCourse,
        left: impl FnOnce(Left) + Send + 'static,
    ) -> Self {
        let mut wishes = video.wishes.clone();
        if let Some((choices, title)) = &choices {
            let choices = choices.lock().unwrap_or_else(PoisonError::into_inner);
            wishes.choice = choices.of(title).unwrap_or_default();
        }
        let (server, session, id) = (
            video.server.clone(),
            video.session.clone(),
            video.id.clone(),
        );
        let told = Told {
            position: video.start,
            video,
            choices,
            teller,
            has_played: false,
            is_over: false,
            left: Some(Box::new(left)),
        };
        told.tell(Moment::Start);
        Self {
            location: server.video(&id),
            file: None,
            title: Some(told.video.title.clone()),
            start: told.video.start,
            wishes,
            subtitles_size: told.video.subtitles_size,
            find_subtitles: Some(Box::new(move || {
                server.subtitles(&session, &id).unwrap_or_else(|error| {
                    warn!(%error, "the film may lack subtitles");
                    Vec::new()
                })
            })),
            find_course: Some(find_course),
            memory: Box::new(told),
        }
    }
}
